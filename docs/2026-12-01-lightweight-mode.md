# 轻量模式（feat/lightweight-mode）

2026-12-01 · 基于 v0.4.11 / Tauri 2.12.7

## 范围

只保留「轻量模式」；任何页面/动画改动都回退给上游处理，避免以后同步上游时大改。

## 功能

`设置 → 运行 → 轻量模式（关闭窗口时释放界面）`。默认关闭。

开启后，关闭窗口到托盘会调用 `WebviewWindow::destroy()`，关闭 WebView2 控制器，整个
`msedgewebview2.exe` 进程树退出；只留下托盘图标和 Rust 采集线程。点击托盘图标或再次启动
应用会重建窗口。关闭时记住窗口的位置、尺寸与最大化状态，重建时恢复（位置落在所有显示器
之外时只恢复尺寸）。

实测（v0.4.11 + 本改动，release）：

| 状态 | 进程数 | 内存 | CPU（单核） |
| --- | --- | --- | --- |
| 普通模式，隐藏到托盘 | 7 | 约 545 MB | 约 150% |
| 轻量模式，已释放 | 1 | 44 MB | 0.9–1.1% |
| 轻量模式，托盘重开 | 7 | 约 520 MB | 2.5% |

（普通模式的高占用是上游现有的呼吸灯动画导致的，交给上游修；本分支不碰。）

## 实现要点

- `window.lightweight_mode` 存于 `app_settings`，由专用命令 `set_lightweight_mode_preference`
  写入；`get_app_settings` 返回 `lightweight_mode` / `_configured`。
- 设置文件导出/导入：`SettingsSection.lightweight_mode`（布尔），导入时按“true”/“false”
  写入同一个存储键；旧版设置文件没有该字段时保留本机选择。
- 销毁最后一个窗口会触发 `RunEvent::ExitRequested { code: None }`，需 `api.prevent_exit()`；
  托盘「退出」走 `code: Some(0)`，不受影响。
- 建窗不能在 webview2 事件处理器里同步执行（Windows 死锁，wry#583），故在独立线程里
  `WebviewWindowBuilder::from_config` 重建，沿用 `main` 标签（capability 按标签匹配），
  并重新套用任务栏图标与文字大小。
- 窗口销毁后 `FindWindowW` 找不到窗口，第二次启动改为通过命名事件
  `Local\GlobalSoftwareTimer.Activate` 通知运行中的实例重建。
- 几何存于 `window.geometry`，只保留宽高至少 400×300 的合理值。

## 取舍

- 重开窗口是整页重载，前端状态和滚动位置会丢失；`localStorage` 与数据库设置不受影响。
- 首次显示可能有短暂空白。
