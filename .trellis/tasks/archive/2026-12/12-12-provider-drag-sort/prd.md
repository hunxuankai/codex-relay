# 修复 Windows 鼠标拖拽排序

## 需求与事实
用户长按手柄不能排序。ProviderList.vue:34 已实现 DOM 拖放，tauri.conf.json:17 主窗口未关闭原生拖放；Tauri 文档确认 Windows HTML5 拖放要求 dragDropEnabled=false。

## 验收
- 主窗口允许 HTML5 拖放。
- 手柄 drop 和方向键产生同一排序；busy/单项禁用；持久化、失败恢复与选中保持。
- 窗口配置断言先失败，修复后列表及 useProviders 回归通过。

## 约束
用户已要求修复；局部切片采用 PRD，无真实配置访问，无新依赖。
