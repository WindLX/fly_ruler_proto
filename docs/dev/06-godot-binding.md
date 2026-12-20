# Godot 绑定：接收飞行快照

在 FlyRuler Viz 或自己的 Godot 工程里显示飞机时，先确定谁接收 Python 发来的 UDP 数据。一个数据源只需连接一个服务端，其他画面可以订阅同一条回放时间线。

| 场景 | Godot 角色 | 数据路径 |
| --- | --- | --- |
| 只开 Godot，离线演示模型 | `server` | Python → Godot 内嵌内核 → 快照 |
| 已启动独立服务端或 MSFS 桥 | `client` | Python → 已有服务端 → 游标订阅 → Godot |

默认角色是 `server`，监听 UDP `0.0.0.0:18002`（`core/src/config.rs:60-65`）。管理接口只允许回环地址，默认 `127.0.0.1:18003`（`bindings/godot/src/model.rs:29-41`、`bindings/godot/src/model.rs:88-102`）。同机已有服务占用端口时，不要用默认配置再启动一个服务端。

## 安装到工程

扩展面向 Linux x86_64 的 Godot 4.8。准备 Rust、Node.js、pnpm 和 Godot 编辑器，在 Proto 仓库根执行：

```bash
export GDRUST_GODOT_BIN=/usr/bin/godot-mono
just _check-version
pnpm --dir web install --frozen-lockfile
bindings/godot/scripts/install_addon.sh /path/to/project debug
```

把路径换成包含 `project.godot` 的目录。安装器构建 Web 控制台与 Rust 动态库，替换工程的 `addons/fly_ruler_proto/`。该目录只放生成物，自己的脚本放在外面。切换引擎或协议版本后重新构建并重启编辑器。清单的 `protocol_version` 应与 Python 的 `get_protocol_version()` 相同；引擎最低版本则由 `bindings/godot/templates/fly_ruler_proto_godot.gdextension:3` 指定。

## 接收第一帧

将以下脚本挂在场景中的 Node 上运行，再用 [Python 客户端](02-python-binding.md) 向本机 UDP 18002 发送状态。只在本机演示时，显式绑定回环地址。

```gdscript
extends Node

var runtime := FlyRulerRuntime.new()

func _ready() -> void:
    add_child(runtime)
    var config := FlyRulerRuntimeConfig.new()
    config.udp_listen = "127.0.0.1:18002"
    runtime.runtime_error.connect(func(message: String) -> void: push_error(message))
    runtime.snapshot_published.connect(_on_frame)
    if not runtime.start(config):
        push_error(runtime.last_error())

func _on_frame(frame: FlyRulerFrameSnapshot) -> void:
    for aircraft in frame.aircraft:
        print(aircraft.name, " NED (m): ", aircraft.position_ned_m)

func _exit_tree() -> void:
    runtime.shutdown()
```

只订阅已有服务时，把上面的 `config.udp_listen` 赋值替换为以下三行。地址填服务端的 UDP 端口，不是 HTTP 管理端口：

```gdscript
config.role = "client"
config.server_address = "127.0.0.1:18002"
config.management_enabled = false
```

`start()` 返回真表示已启动工作线程。等 `status_changed` 报告 `running` 再发送命令，监听 `runtime_error` 处理绑定端口或连接失败。默认启用管理接口时，服务端还要求 `web_root` 下存在 `index.html`（`bindings/godot/src/lib.rs:645-691`、`bindings/godot/src/model.rs:142-158`）。

## 从快照到模型

工作线程处理网络和内核操作，主线程在 `process()` 取出快照并发出 `snapshot_published`。快照通道容量为一，不能把收到的帧数当作源端更新次数。连续运动按源时间戳处理；起落架等离散动作可读 `has_gear_down` 和 `gear_down`，订阅端另有 `cursor_events_published` 和 `stream_reset` 信号（`bindings/godot/src/lib.rs:517-555`、`bindings/godot/src/lib.rs:623-679`）。

| 快照属性 | 含义 | 接入注意 |
| --- | --- | --- |
| `telemetry` | 自定义字段字典数组 | 按 stream 和 field 配对；缺少 value 不代表零 |
| `position_ned_f64` | 北、东、下，米，`PackedFloat64Array` | 大范围飞行先按分量减去局部原点，再构造 `Vector3`（`bindings/godot/src/lib.rs:535-538`） |
| `position_ned_m` | 北、东、下，米 | 以 Godot 的 −Z 为北时，世界坐标为 (东, −下, −北) |
| `velocity_frd_mps` | 前、右、下，米/秒 | 计算地速前先按姿态旋转到导航系 |
| `attitude_wxyz` | 机体系到 NED 的姿态 | wire 按 w、x、y、z，扩展已按 x、y、z、w 构造 Godot Quaternion，不再重排 |
| `derived`、`control_surfaces` | 派生量与操纵面字典 | 可选量先用 `has()` 区分缺失与零 |
| `propulsors` | 推进器字典数组 | 按标识或显式索引关联动画，不以数组位置代替发动机编号 |

字段转换见 `bindings/godot/src/lib.rs:1392-1514`。模型选择、坐标基变换、渲染插值、相机和 HUD 留在消费端。MSFS 另需地理位置，见 [MSFS 绑定](04-msfs-binding.md)。

## 自定义遥测

内嵌 server 从各流取不晚于当前游标的最近样本，不做插值。查找窗口取 2 秒与各流三个标称周期中的最大值；窗口内无样本时仍返回字段定义。只读 client 的 CursorAircraftSnapshot 不携带遥测，因此数组为空（`bindings/godot/src/model.rs:184-195,339-385`）。

每个字段包含 stream、name、field、label、group、unit、description、type 和 rate。样本存在时另有 timestamp 和 age（秒），value 按声明返回 float、int 或 bool；非有限浮点数省略 value。先检查字典的 has("value")。FlyRulerToml.parse_document(text) 只解析文本，成功返回 Dictionary，失败返回错误字符串；配置语义由消费端定义（`bindings/godot/src/telemetry.rs:5-75`）。

## 回放与会话

只有处于运行状态的 `server` 可以调用 `pause()`、`seek()`、`play()`、`step()`、`set_live()` 等控制命令。只读客户端跟随服务端游标，需要改动时间线时操作服务端控制台（`bindings/godot/src/lib.rs:737-796`、`bindings/godot/src/lib.rs:812-830`）。

保存和加载传入会话名，不传文件路径。名称只允许 ASCII 字母、数字、连字符和下划线。返回 0 表示命令未受理；返回正数时，用该操作 ID 匹配 `operation_completed` 的最终结果（`bindings/godot/src/lib.rs:650`、`bindings/godot/src/lib.rs:839-861`）。
