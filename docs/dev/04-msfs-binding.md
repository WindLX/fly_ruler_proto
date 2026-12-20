# MSFS 桥接实现

`bindings/msfs` 在桥接进程内启动 UDP 服务端，接收外部仿真程序上报的状态。桥按实时或回放游标从内核取样，通过 SimConnect 写入 MSFS 2024 的用户机和可选 AI 机（`bindings/msfs/src/bridge.rs:29-46`、`bindings/msfs/src/bridge.rs:94-140`）。

## 模块划分与编译门

二进制入口是 `fly-ruler-msfs-bridge`（`bindings/msfs/Cargo.toml:8`）。`lib.rs` 承载全部与平台无关的逻辑，只有 `simconnect` 模块带 `#[cfg(windows)]`（`bindings/msfs/src/lib.rs:9-11`）；`main.rs` 同样分两个入口，Windows 下走桥接主循环，其他平台走提示路径（`bindings/msfs/src/main.rs:3-26`）。

非 Windows 机器上运行 `cargo test -p fly_ruler_proto_msfs` 可测试库内的帧映射和平滑，以及二进制侧的配置解析。实际连接、选机和渲染循环只在 Windows 目标编入（`bindings/msfs/src/main.rs:1-8`）。

## 帧模型

帧由几个纯数据结构组成，单位与符号约定都写在字段注释里：

- `MsfsPose`（`bindings/msfs/src/lib.rs:19`）：WGS-84 纬度、经度、海拔米，以及 MSFS 的俯仰、滚转、真航向（弧度）。
- `ControlSurfaces`（`bindings/msfs/src/lib.rs:36`）：左右副翼、升降舵、方向舵与左右襟翼、扰流板，全部是 `Option<f64>`，缺省表示该机型没有对应通道。
- `MsfsAirData`（`bindings/msfs/src/lib.rs:56`）：机体速度与角速度。
- `PropulsorThrottles`（`bindings/msfs/src/lib.rs:73`）与聚合结构 `MsfsFrame`（`bindings/msfs/src/lib.rs:80`）。
- 错误类型 `FrameError`（`bindings/msfs/src/lib.rs:93`）、可写控制面枚举 `Surface`（`bindings/msfs/src/lib.rs:116`）、起落架事件枚举 `GearCommand`（`bindings/msfs/src/lib.rs:135`）。

## 状态到帧的映射

`frame_from_state()` 要求同时提供 `derived` 和 `attitude`。位置取自 `derived.lat/lon/altitude`（度、度、米），不能用局部 NED 位置替代。桥校验坐标范围，将俯仰与滚转取反，真航向归入 [0, 2π)（`bindings/msfs/src/lib.rs:388-416`）。推进器按 `index` 1 至 4 写油门，重复槽位以后一个有效值为准，无槽位不写入（`bindings/msfs/src/lib.rs:545-558`）。

反向展开由 `frame_control_values()`（`bindings/msfs/src/lib.rs:576`）完成，它把一帧摊平成一串 `(Surface, f64)`，交给 SimConnect 逐通道写入。

机型选择在 `select_aircraft_at()`（`bindings/msfs/src/lib.rs:162`），起落架这类离散事件由 `GearEventTracker`（`bindings/msfs/src/lib.rs:198`）做边沿检测，避免把持续状态误报成事件。跳转、切机或重连时仅恢复当前生命周期内最近的 `flyruler.control.gear_up` 或 `flyruler.control.gear_down`，不会从上一次生成的同名 ID 继承命令（`bindings/msfs/src/lib.rs:279-313`）。

## 平滑与实时缓冲

网络侧到达的状态与模拟器渲染周期不同步，中间层由 `smoothing.rs` 承担：

- `LiveFrameBuffer`（`bindings/msfs/src/smoothing.rs:151`）按渲染周期取帧，`LiveSmoothingConfig`（`bindings/msfs/src/smoothing.rs:60`）决定缓冲深度与超时。
- `SmoothingMode`（`bindings/msfs/src/smoothing.rs:10`）选择插值方式，`FrameSource`（`bindings/msfs/src/smoothing.rs:101`）区分最新样本、插值、外推与保持。
- `PushResult`（`bindings/msfs/src/smoothing.rs:88`）区分追加、同时间戳替换、非法时间戳与乱序丢弃，`SmoothingStats`（`bindings/msfs/src/smoothing.rs:125`）累积统计用于排障。

每架飞机对应一个 `AircraftRuntime`，由 `process()` 选取样本并驱动写回（`bindings/msfs/src/aircraft.rs:89`、`bindings/msfs/src/aircraft.rs:131`、`bindings/msfs/src/aircraft.rs:267`）。

## SimConnect 层

`SimConnectClient`（`bindings/msfs/src/simconnect.rs:218`）封装 FFI：打开连接、注册数据定义、读取分派、写回数据与发送客户端事件。错误枚举 `SimConnectError`（`bindings/msfs/src/simconnect.rs:119`）与异常包装 `SimConnectException`（`bindings/msfs/src/simconnect.rs:127`）把 C 层返回码翻译成 Rust 错误。AI 飞机的创建请求由 `AiCreateRequest`（`bindings/msfs/src/simconnect.rs:148`）描述。

## 配置

命令行参数由 `Args`（`bindings/msfs/src/config.rs:16`）定义，`load()`（`bindings/msfs/src/config.rs:127`）负责合并命令行、TOML 文件与默认值。

`BridgeConfig`（`bindings/msfs/src/config.rs:111`）的关键项：UDP 监听地址 `listen`、飞机 ID 过滤 `aircraft_id`、渲染频率 `render_hz`（Hz，省略时取 `tick_hz`，见 `bindings/msfs/src/config.rs:155-156`）、失联阈值 `stale_timeout_ms`、AI 飞机开关与上限（`enable_ai_aircraft`、`ai_aircraft_title`、`max_ai_aircraft`）、平滑配置 `smoothing`、内嵌管理接口 `management_enabled` 与 `http_listen`。

## 交叉编译与打包

`bindings/msfs/build.rs` 只在 Windows 目标下做事：先解析 SDK 根目录（`MSFS2024_SDK` 环境变量，缺省落回仓库内 `.msfs2024-sdk/MSFS 2024 SDK`，`bindings/msfs/build.rs:5-14`）；非 Windows 目标直接返回（`bindings/msfs/build.rs:21-23`）；随后断言 `SimConnect.h`、`SimConnect.lib`、`SimConnect.dll` 存在（`bindings/msfs/build.rs:33-39`）并检查头文件含必需的导出符号（`bindings/msfs/build.rs:42-53`）；最后设置链接参数并把 `SimConnect.dll` 复制到可执行文件旁边（`bindings/msfs/build.rs:55-66`）。

日常命令是 `just msfs build`（debug 交叉编译）、`just msfs build-release`、`just msfs check`（交叉 clippy）与 `just msfs package`（调用 `scripts/package_msfs_bundle.sh` 产出分发压缩包）。这些都不属于默认本机验证，需要显式调用。

## 测试

与平台无关的部分有单元测试：帧映射与事件在 `bindings/msfs/src/lib.rs:580` 起，平滑与缓冲在 `bindings/msfs/src/smoothing.rs:563` 起，配置解析在 `bindings/msfs/src/config.rs:310` 起。SimConnect 调用本身只能在 Windows 上验证，因此新增映射字段时要把"能离线断言的部分"尽量留在 `lib.rs` 与 `smoothing.rs`。

## 扩展点

新增写回通道时，先从 `core/proto/fly_ruler.proto` 确认字段和单位，更新 `frame_from_state()` 的映射（`bindings/msfs/src/lib.rs:388`）。连续操纵面由 `frame_control_values()` 展开，起落架事件由 `GearEventTracker` 跟踪。最后检查 `ObjectSession::apply()` 与 SimConnect 写入函数，确保选中的用户机或 AI 机收到对应通道（`bindings/msfs/src/aircraft.rs:39-68`、`bindings/msfs/src/simconnect.rs:544-638`）。

配套的可运行示例是 `bindings/python/examples/02_control_msfs.py` 与 `bindings/python/examples/06_ai_fleet_msfs.py`，清单与运行方式见 `bindings/python/examples/README.md`。

## 相关页面

- [架构总览](01-architecture.md)
- [wire schema 与兼容规则](advanced/wire-schema.md)
- [扩展点与验证](05-extending.md)
- [内核分层与并发](advanced/kernel-concurrency.md)
- `docs/guide/02-quickstart.md`
