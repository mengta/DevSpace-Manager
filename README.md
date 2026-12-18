# DevSpace Manager

> Windows 开发环境空间管理工具 · 开源免费 · 本地优先

将 Docker、Maven、Gradle、Node.js、npm、pnpm、Python、Rust、WSL 等开发环境的缓存、依赖库和数据目录迁移到其他磁盘，修改组件缓存地址，同时保证原有开发工具正常工作。

## 特性

- **15 类工具支持**：Docker、Maven、Gradle、Node.js、npm、pnpm、Python、Rust（Cargo）、WSL、Hugging Face、Go、Playwright、uv、Yarn、系统临时目录
- **4 种迁移策略**：官方配置改写、NTFS Junction、符号链接、文件复制
- **2 级完整性校验**：快速校验（文件大小比对）、严格校验（SHA-256 哈希）
- **可追踪、可验证、可回滚**：每次迁移生成快照，校验失败自动回滚
- **安全优先**：不主动删除源文件，不修改项目源码，保护名单防止误操作
- **磁盘告警**：可用空间低于阈值时提醒
- **深色主题 UI**：VS Code 风格，简洁高效

## 系统要求

- Windows 10 1809+ / Windows 11
- Rust 1.75+（开发构建时需要）
- Node.js 22+（开发构建时需要）

## 安装

### 从发布版安装

前往 [Releases](https://github.com/mengta/DevSpace-Manager/releases) 页面下载 MSI 安装包，双击安装即可。

### 从源码构建

```bash
# 安装依赖
npm install

# 开发模式运行
npm run tauri dev

# 构建生产版本（生成 MSI 安装包）
npm run tauri build
```

## 使用说明

### 首次启动

首次启动会进入向导流程：

1. **欢迎页**：了解工具功能
2. **权限检查**：建议以管理员身份运行（创建符号链接需要）
3. **磁盘选择**：选择默认迁移目标磁盘
4. **迁移建议**：查看推荐的迁移项
5. **完成**：进入主界面

### 核心功能

- **仪表盘**：查看磁盘空间、环境占用、可释放空间、最近任务
- **环境扫描**：快速/深度扫描开发环境，查看可迁移目录
- **迁移中心**：选择源目录、目标磁盘、迁移策略，执行迁移
- **环境管理**：查看各工具详情，健康检查，恢复已迁移目录
- **迁移任务**：查看任务列表、进度、日志，支持取消/重试/回滚
- **阈值告警**：磁盘可用空间低于阈值时提醒
- **设置**：配置默认策略、保护路径、日志、快照保留

### 迁移策略说明

| 策略 | 说明 | 适用场景 |
|------|------|----------|
| 官方配置 | 修改工具配置文件指向新路径 | Docker daemon.json、Maven settings.xml 等 |
| Junction | 复制内容后创建 NTFS Junction | 目录重定向，无需管理员权限 |
| 符号链接 | 复制内容后创建符号链接 | 需要管理员或开发者模式 |
| 文件复制 | 仅复制不重定向 | 纯备份场景 |

## 配置文件

所有数据存储于 `%APPDATA%\devspace-manager\`：

| 文件/目录 | 说明 |
|-----------|------|
| `settings.json` | 全局设置（默认策略、阈值、保护名单等） |
| `state.db` | SQLite 数据库（任务、快照、规则、审计日志） |
| `logs/` | 日志文件，按天滚动，默认保留 30 天 |
| `snapshots/` | 回滚快照，默认保留 50 份 |

### settings.json 字段

```json
{
  "default_target_drive": "D:",
  "default_method": "Junction",
  "default_verify_level": "Quick",
  "alert_threshold_percent": 15,
  "snapshot_retention": 50,
  "log_level": "Info",
  "log_retention_days": 30,
  "dashboard_refresh_seconds": 30,
  "scan_timeout_seconds": 60,
  "deep_scan_enabled": false,
  "snapshot_enabled": true,
  "excluded_paths": [],
  "protected_paths": ["C:\\Windows", "C:\\Program Files"]
}
```

## 开发

### 技术栈

- **前端**：Vue 3 + TypeScript + Vite + Pinia + Vue Router
- **后端**：Rust + Tauri 2
- **存储**：SQLite (rusqlite) + JSON
- **类型共享**：ts-rs（Rust → TypeScript 自动生成）

### 项目结构

```
src/                    # Vue 前端
  components/           # UI Kit 组件
  composables/          # IPC 封装层
  stores/               # Pinia 状态管理
  views/                # 页面组件
  types/                # 共享类型定义
src-tauri/              # Rust 后端
  src/
    api/                # Tauri 命令与事件
    services/           # 应用服务编排
    domain/             # 领域核心逻辑
    infra/              # 基础设施（WinAPI、FS、存储）
```

### 构建命令

```bash
npm run dev          # Vite 开发服务器
npm run build        # 前端构建（typecheck + vite build）
npm run typecheck    # TypeScript 类型检查
npm test             # 运行前端单元测试
npm run tauri dev    # Tauri 开发模式
npm run tauri build  # Tauri 生产构建
cargo test           # Rust 单元/集成测试
```

## 开源协议

[MIT License](LICENSE)

## 致谢

DevSpace Manager 由开源社区贡献者共同维护。感谢所有参与开发、测试和反馈的用户。
