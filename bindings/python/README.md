# fly_ruler_proto_python

`fly_ruler_proto_python` 是 FlyRuler 协议的 Python 绑定。Rust 侧 `_core`（PyO3）提供协议类型与 UDP 客户端，Python 侧提供 `FlyRulerClient` 等高层封装，并附带一个命令行自检入口。要求 Python 3.12+。

## 目录结构

- `src/lib.rs`、`src/client.rs`、`src/protocol.rs` —— PyO3 扩展 `fly_ruler_proto_python._core`（`crate-type = cdylib`）。
- `src/fly_ruler_proto_python/` —— 纯 Python 包：`__init__.py`（导出面与 `main()`）、`client.py`（`FlyRulerClient`、`create_aircraft_state`）、`_core.pyi`（类型存根）。
- `examples/` —— 从连接到多机编队的渐进示例，见 `examples/README.md`。
- `tests/` —— pytest 回归。

## 安装与运行

- 同步依赖：`uv sync --all-groups`。
- 本地安装扩展：`uv run maturin develop`。
- 自检：`uv run fly_ruler_proto_python`，打印协议版本与公开导出面。

使用 Unix 秒时可省略 `spawn_timestamp`，连接后即可发送带当前时间戳的首个事件。使用相对仿真时间时，显式传入 `spawn_timestamp=0.0` 并统一状态、事件和遥测时钟。参见 `examples/03_events_and_telemetry.py`。

发送给 Godot 时，用 `position` 表示局部 NED 位置（米），`velocity` 始终使用机体 FRD 速度（米/秒）。`attitude` 接受 `Attitude` 对象，例如 `Attitude.from_euler((0.0, 0.0, yaw_rad))`。若还要驱动 MSFS，传入含纬度、经度（度）和海拔（米）的 `DerivedState`；只给局部位置无法确定模拟器中的地理位置。

## 测试

- `uv run pytest tests/`（需先构建扩展）。
- 仓库入口：`just check`、`just test`（后者会先跑 `maturin develop`）。
