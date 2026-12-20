# fly_ruler_proto_godot

`fly_ruler_proto_godot` 是 FlyRuler 协议的 Godot 4.8 GDExtension（Rust `godot` crate，feature `custom-godot`）。它把内核的运行时配置、快照与回放游标暴露为 Godot 可调用的 `RefCounted` / `Node` 类型。

## 目录结构

- `src/lib.rs` —— 扩展入口与 GDExtension 类型：`FlyRulerAircraftProfileConfig`、`FlyRulerRuntimeConfig`、`FlyRulerAircraftSnapshot`、`FlyRulerFrameSnapshot`、`FlyRulerRuntime`（`Node`）。
- `src/model.rs`、`src/aircraft_profile.rs` —— 快照帧构造与机型配置文件解析。
- `templates/fly_ruler_proto_godot.gdextension` —— 插件描述（Godot 4.8+，仅 Linux x86_64）。
- `templates/fly_ruler_runtime_example.gd` —— 最小运行时示例。
- `scripts/install_addon.sh` —— 构建 `.so` 与 Web 资产并安装到目标 Godot 工程。

远距离飞行请读取 `FlyRulerAircraftSnapshot.position_ned_f64`（北、东、下，米），先以双精度减去渲染原点，再构造 `Vector3`。`position_ned_m` 保留原接口。

## 安装与运行

- 构建：`cargo build -p fly_ruler_proto_godot`，发布版加 `--release`。
- 安装到工程：`bindings/godot/scripts/install_addon.sh <godot_project> [debug|release]`，依赖 `GDRUST_GODOT_BIN`（默认 `/usr/bin/godot-mono`，由根 `justfile` 导出）。

`server` 角色直接接收 Python 推送。若独立服务端或 MSFS 桥已在运行，将 `FlyRulerRuntimeConfig.role` 设为 `"client"`、`management_enabled` 设为 `false`，并将 `server_address` 指向已有服务的 UDP 地址。只读客户端跟随远端回放游标，不发送播放或会话命令。

在 Proto 源码树运行 `just version`，对照安装目录的 `manifest.json` 和服务端 `/api/v1/health` 中的 `protocol_version`。引擎版本或协议版本变化后重新安装扩展。完整示例见源码树中的 `docs/dev/06-godot-binding.md`。

内嵌 server 可通过 `FlyRulerAircraftSnapshot.telemetry` 读取当前游标的自定义遥测。按 stream 与 field 匹配字典并检查 value 是否存在；只读远程 cursor 不包含遥测。`FlyRulerToml.parse_document(text)` 可解析随飞机配置传入的 TOML。详见[开发手册](../../docs/dev/06-godot-binding.md#自定义遥测)。
