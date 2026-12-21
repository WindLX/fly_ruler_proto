# fly_ruler_proto

Protobuf/UDP protocol and data kernel for FlyRuler flight simulations.

`fly_ruler_proto` 把飞行仿真器与外部消费者接到同一条协议上：仿真器按固定频率上报飞机状态与自定义事件，遥测按声明式 schema 独立成流，服务端把状态组织成时间序列供控制台查询与回放。wire schema 是唯一事实源，各语言绑定只做类型映射与生命周期封装。

## 客户端与接收端

Python 生产端在返回客户端前给 Spawn 定时并入队；显式时间戳保持不变。MSFS 和 Godot 在回放跳转时按当前飞机生命周期恢复起落架。Godot 还提供双精度 NED 位置、内嵌服务的自定义遥测样本与 TOML 解析。远端只读游标不携带自定义遥测。以上调整沿用现有 wire 字段，无需更改发送端消息格式。

## 能做什么

- 用 protobuf 描述飞机状态、事件、遥测与协议消息，全部走 UDP 会话，含 ACK、心跳与 best-effort 语义。
- 把每架飞机的状态写入按时间分片的时间序列，提供目录、查询、分页与游标订阅。
- 用 HTTP/WebSocket 管理接口提供图表数据、回放控制、工作区读写与运行配置注入。
- 附带一个 Vue 3 控制台，可直接浏览实时曲线、选择字段、切换回放速度。
- 提供 Python、Godot 与 MSFS 绑定：Python 发送状态、事件和遥测，Godot 托管服务或只读订阅远端快照，MSFS 把状态桥接进模拟器并支持 AI 机队。

本仓库不包含飞行动力学模型：模型通过协议把状态发进来，或者由消费者把状态映射到模拟器。

## 组成

- `core/` —— Rust crate `fly_ruler_proto_core`，含 wire schema、UDP 传输、时间序列存储、回放与管理 API。
- `server/` —— 服务进程 `fly-ruler-server`，同时提供 UDP 接入与 HTTP/WebSocket 管理接口。
- `bindings/python/` —— PyO3 绑定与 Python 高层客户端。
- `bindings/godot/` —— [Godot 4.8 GDExtension](docs/dev/06-godot-binding.md)，当前仅 Linux x86_64。
- `bindings/msfs/` —— MSFS 2024 SimConnect 桥接，面向 Windows 与 Proton。
- `web/` —— Vue 3 控制台前端，构建产物由服务进程托管。

## 安装

内核 crate 从 crates.io 获取：

```bash
cargo add fly_ruler_proto_core
```

Python 绑定从 PyPI 获取，发行名是 `fly_ruler_proto_python`，导入名相同：

```bash
pip install fly_ruler_proto_python
```

需要 Python 3.12+。Windows 与 Linux 都有 wheel，Linux wheel 为 manylinux 产物。

服务进程从 GitHub Release 下载预编译包后解压运行：

```bash
tar -xzf fly-ruler-server-linux-x86_64.tar.gz
./fly-ruler-server --config fly-ruler-server.toml
```

MSFS 桥装在用户空间，一条命令搞定，不需要 sudo：

```bash
curl -fsSL https://raw.githubusercontent.com/WindLX/fly_ruler_proto/main/scripts/install-msfs.sh | bash

# 从本地源码树安装：优先用 dist/fly-ruler-msfs，缺失时执行 just msfs package
bash scripts/install-msfs.sh --source /path/to/fly_ruler_proto
```

脚本把最新 Release 里的桥装到 `~/.local/share/fly-ruler-msfs/`，生成配置 `~/.config/fly-ruler-msfs/fly-ruler-msfs.toml` 与启动命令 `~/.local/bin/fly-ruler-msfs`；`--version vX.Y.Z` 装指定版本，`--source DIR` 改成从本地源码树安装（版本目录名带 `local-` 前缀，加 `--no-build` 就只用已打包产物），`--dry-run` 先看它要做什么，卸载加 `--uninstall`（`--purge` 连配置、日志与会话数据一起删），`--with-service` 额外写一份 systemd user unit（只写文件，不 enable、不 start）。桥不是常驻服务：先启动 MSFS 2024 并进入 Free Flight，再运行 `fly-ruler-msfs`，收工按 Ctrl-C。目录布局、全部选项与 Windows 手工路线见 `docs/guide/01-install.md`。

如果 protontricks 找不到 `appinfo.vdf`，可指定 MSFS 实际使用的 Proton 版本启动，例如 `PROTON_VERSION="Proton Experimental" fly-ruler-msfs`。安装时加 `--proton-version "Proton Experimental"` 可将它设为启动器的默认值。

在源码仓库里开发时，用本目录的 justfile 同步依赖并本地安装扩展模块：

```bash
cd packages/fly_ruler_proto
just setup
```

在 Godot 4.8 项目中接收数据，运行 `bindings/godot/scripts/install_addon.sh /path/to/project`。使用 FlyRuler Viz 时，在 Viz 目录执行 `just install-addon` 即可。若已有独立服务端或 MSFS 桥，选择 Godot 的 `client` 角色，关闭本地管理接口并填写已有服务的 UDP 地址。

## 快速开始

先启动服务，默认监听 UDP `127.0.0.1:18002` 与管理接口 `127.0.0.1:18003`，配置文件缺省的路径是运行目录下的 `fly-ruler-server.toml`：

```bash
pnpm --dir web build
just dev server
```

再用客户端接入，构造客户端即完成握手并注册飞机：

```python
from fly_ruler_proto_python import FlyRulerClient, create_aircraft_state

with FlyRulerClient("127.0.0.1:18002", "F-16") as aircraft:
    aircraft.update_state(create_aircraft_state(position=(100.0, 0.0, -1000.0)))
    aircraft.create_event("flyruler.control.gear_down")
```

浏览器打开 `http://127.0.0.1:18003` 就是控制台，可以看到刚注册的飞机与它的状态曲线。`close()` 幂等，`with` 退出后继续发送状态会得到 `ConnectionError`。

## 示例

`bindings/python/examples/` 按由简到繁排列，从连接与推送状态、MSFS 控制，到事件与遥测、会话与回放，再到多机并发与 AI 机队；每个脚本对应 `docs/guide/` 的一章。阅读顺序与运行前提见 `bindings/python/examples/README.md`。

## 文档与开发

- 用户手册：`docs/guide/` —— 安装、快速开始、控制台、控制、遥测、会话、排障与独立服务端。
- 开发者手册：`docs/dev/` —— 架构与分层、wire schema、UDP 会话、存储与回放、服务与管理接口、各语言绑定实现、扩展点与验证。
- 接口参考：`docs/dev/api.md` —— Python 公开面与 Rust 公开模块的索引，签名细节见自动生成的 API 参考。
- 发布流程：`RELEASING.md` —— 版本修改、门禁、打标签与各分发渠道的发布步骤。
- 命令以 `just --list` 为准：`just setup`、`just fmt`、`just check`、`just test`、`just build`、`just pre-commit`；开发期起服务与控制台用 `just dev`，MSFS 与 Windows 步骤用 `just msfs <任务>`。
