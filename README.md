# DevBrief

面向开发者个人使用的轻量级 Windows 工作报告助手。DevBrief 读取用户选择的本地 Git 提交、未提交修改和文档材料，结合手工补充与可配置提示词，请求 DeepSeek 生成日报和周报草稿。

当前版本：`0.2.1`。界面使用简体中文，代码、标识符和数据库字段使用英文。

## 核心原则

- **本地优先**：业务数据、配置和采集结果保存在本机 SQLite，不依赖自建服务器。
- **人工在环**：AI 只生成草稿，必须经用户编辑、审核并主动归档。
- **Git 只读**：采集不会修改用户仓库的分支、索引或提交历史。
- **最小必要发送**：只发送用户确认的材料，不自动上传完整源代码或 Git diff。
- **可追溯**：保留输入材料、提示词版本、模型原始输出、编辑内容和报告关联。

## 主要功能

- 多本地 Git 仓库、多个作者邮箱及别名配置，按本机日期和提交者时间采集提交。
- 提交预览、勾选、重新扫描，以及单个仓库失败时的明确错误提示。
- 未提交修改摘要，支持逐文件加载、预览并选择是否发送代码片段。
- DOCX、Markdown、TXT 文档解析和摘要生成，确认摘要后才能纳入日报事实来源。
- 手工补充会议、联调、学习、调试等 Git 无法证明的工作内容。
- 公司日报、公司周报、学校实习周报三类独立提示词模板和报告记录。
- 草稿编辑、自动保存、重新生成、历史版本、审核归档及源日报变化标记。
- 历史查询、剪贴板复制、UTF-8 文本和 Markdown 导出。
- 统一工作日、节假日和临时加班设置，三类报告独立提醒及错过提醒补偿。
- 托盘常驻、单实例、开机启动、Windows 通知和点击通知定位报告。
- 数据库备份与恢复，恢复前自动创建安全备份并保留提示。
- 页面内 AppAlert 与全局 ElMessage 浮层提示，重要错误和 AI 结果可持续显示。

## 技术栈

| 层次 | 技术 |
| --- | --- |
| 桌面容器 | Tauri 2 |
| 前端 | Vue 3、TypeScript、Vite、Element Plus（局部二次封装） |
| 本地核心 | Rust、Tauri commands |
| 数据库 | SQLite、版本化 SQL 迁移 |
| Git 与网络 | 只读 Git 命令、DeepSeek 兼容 HTTPS API |
| 凭据保护 | Windows 凭据管理器 |
| 包管理 | pnpm |

## 环境要求

- Windows 10/11 x64；
- Node.js `^22.12.0`、`^24.0.0` 或 `>=26.0.0`；
- pnpm `10.34.9`，可通过 Corepack 启用；
- 稳定版 Rust 和 Cargo；
- Git；
- Microsoft Edge WebView2 Runtime；
- 使用 AI 功能时，需要可用的 DeepSeek 兼容接口和 API Key。

## 快速开始

```bash
corepack enable
pnpm install
pnpm tauri dev
```

首次使用时建议按以下顺序配置：

1. 在“仓库和作者”中添加本地仓库、作者邮箱和别名；
2. 在“模型与提示词”中配置 HTTPS 接口、模型、API Key、超时和输出上限；
3. 在“工作日设置”和“提醒设置”中调整工作日与截止规则；
4. 在今日工作台选择事实材料，预览实际发送内容后生成草稿；
5. 编辑、审核并主动归档，再基于归档日报生成公司或学校周报。

## 常用命令

| 命令 | 用途 |
| --- | --- |
| `pnpm dev` | 启动前端开发服务，桌面专属能力不可用 |
| `pnpm dev:style` | 使用虚构数据预览界面，不请求真实 AI 或修改本机业务数据 |
| `pnpm tauri dev` | 启动完整桌面开发应用 |
| `pnpm lint` | ESLint 检查 |
| `pnpm typecheck` | Vue 和 TypeScript 类型检查 |
| `pnpm test` | 前端 Vitest 测试 |
| `pnpm build` | 类型检查并构建前端生产资源 |
| `cargo test --manifest-path src-tauri/Cargo.toml` | Rust 单元与集成测试 |
| `cargo fmt --check --manifest-path src-tauri/Cargo.toml` | Rust 格式检查 |
| `pnpm tauri build --bundles msi` | 构建 Windows MSI 安装包 |

MSI 默认输出到：

```text
src-tauri/target/release/bundle/msi/DevBrief_<版本号>_x64_en-US.msi
```

安装时可能显示 Windows UAC 确认框。重复构建同一版本号时，直接运行新生成的 MSI 即可，升级和文件替换由 Windows Installer 处理。

## 目录结构

```text
src/                       Vue 渲染层
  components/              自研组件及局部 Element Plus 二次封装
  domain/                  可测试的日期、报告、标签和选择规则
  services/                类型化 IPC、系统能力及浮层提示服务
  styles/                  全局样式与 Element Plus 面板主题
  views/                   工作台、历史和设置页面
  preview/                 虚构预览数据和命令适配
src-tauri/
  src/                     Rust 应用服务与 Tauri commands
  migrations/              SQLite 版本化迁移
.kimi-code/AGENTS.md        项目开发与协作约定
```

## 数据与隐私

- SQLite 文件位于应用数据目录，不放入项目仓库，构建产物和数据库文件均已加入 `.gitignore`。
- API Key 由 Windows 凭据管理器保存，不写入 SQLite 明文、源码、普通日志、导出文件或备份文件。
- DeepSeek 请求由 Rust 后端通过 HTTPS 发起，避免在页面日志或前端持久化存储中暴露密钥。
- 日报和周报默认只发送所选提交元数据、用户手工描述、确认摘要和提示词。
- 未提交代码片段需要逐文件加载、预览并明确勾选；文档原文只在预览确认后用于摘要生成。
- 日志不记录完整 API Key、Authorization 请求头或完整敏感提示内容。
- 归档仅表示本地审核完成，不会自动提交到公司或学校系统。

## 测试与验证

提交改动前建议运行：

```bash
pnpm lint
pnpm typecheck
pnpm test
pnpm build
cargo fmt --check --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml
```

纯逻辑和预览测试使用临时仓库、合成提交与虚构数据，不依赖开发者私人仓库，也不需要真实 API Key。

以下平台行为应在 Windows 安装版中按需人工验证：

- 中文及含空格的仓库路径；
- Windows 通知、通知点击、托盘退出、单实例和开机启动；
- 睡眠或休眠唤醒后的补提醒；
- API Key 重启可用，且不出现在数据库和日志明文中；
- 断网、错误 Key、超时和接口异常时草稿不丢失；
- 剪贴板、UTF-8 导出、数据库备份与恢复。

## 协作开发

开始修改前请阅读 `.kimi-code/AGENTS.md`，其中包含产品边界、领域规则、编码约定和完成定义。

- 不提交真实 API Key、令牌、密码、私钥或个人敏感信息；测试数据使用虚构内容。
- 核心规则变化应同步更新类型、迁移和相关测试。
- 不为了采集数据修改用户真实仓库，不在无关任务中执行提交、推送或历史修改。
- 不擅自扩大为云同步、多人权限、自动提交、统计看板或动态插件系统。
- 未经讨论，不整体替换 Tauri、Vue、Rust、SQLite 或 pnpm。

## 当前边界

- 一期仅支持单用户、单 Windows 设备，不包含账号和权限体系。
- 不提供云同步、自动提交、工作强度热力图或通用插件市场。
- 不主动上传完整源代码或 diff，不推断未提交工作为既成事实。
- 提醒基线为托盘常驻、开机启动和补提醒，不包含完全退出后的 Windows 任务计划集成。

## 许可证

本项目基于 MIT 许可证开源，详见 [LICENSE](LICENSE)。
