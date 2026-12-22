<div align="center">

<img src="src-tauri/icons/128x128.png" alt="JMComic Shelf Refine 图标" width="88">

# JMComic Shelf Refine

**Windows 桌面版 · 多账号收藏管理、图片超分与本地画廊**

[下载最新版本](https://github.com/1chh1/JMComic-Shelf-Refine/releases/latest) · [使用与备份](#数据与备份) · [从源码构建](#从源码构建) · [上游项目](https://github.com/Slumber999/JMComic-Shelf)

</div>

Refine 是 [JMComic-Shelf](https://github.com/Slumber999/JMComic-Shelf) 的非官方桌面分支，保留了原项目的漫画搜索、排行榜、每周连载、收藏夹索引、漫画与小说阅读、下载任务、本地书库以及 CBZ / PDF 导出等功能。

这个版本重点解决两个问题。**多个账号收藏了同一本漫画，怎样只下载一次？阅读时遇到小字或想单独留下的一页，怎样看清、保存并找到出处？**

## 快速开始

在 [Releases](https://github.com/1chh1/JMComic-Shelf-Refine/releases) 下载 Windows x64 的 `.exe`，双击运行，无需解压源码或安装开发工具。程序使用 Microsoft Edge WebView2。如果系统缺少运行环境，可从 [Microsoft](https://developer.microsoft.com/microsoft-edge/webview2/) 安装 Evergreen Runtime。

已有桌面版用户请先退出原有窗口并备份重要数据。Refine 沿用原有多账号数据目录，移动 EXE 不会移动账号数据。同一账号再次启动会唤起已有窗口。

## 多账号收藏管理

### 找出重复收藏，只下载一份

1. 从右上角的「账号管理」为每个账号打开独立窗口，各自登录。账号配置、正式收藏索引和自定义标签按账号隔离。
2. 在各窗口的「收藏总览」中分别点击「同步当前账号」。同步由用户手动发起。之后打开总览可直接查看本地记录。
3. 在任一窗口点「刷新本地档案」，筛选「已确认重复收藏」。同一 JM 编号只显示一行，行内列出收藏它的账号和文件夹。
4. 勾选后可批量下载，也可以「复制到当前账号」。复制会向当前账号添加正式收藏，保留来源账号的收藏。

总览支持按标题、作者、漫画标签、自定义标签和收藏账号数排序。服务端可能只返回前 2,000 本。同步不完整时，之前见过但本次未读到的记录会标为「待确认」。从未返回过的条目无法凭空补齐。

### 给正式收藏打自己的标签

在漫画卡片或详情中打开「本地标签」。已有标签直接点选，找不到时再新增。一本漫画可以有多个标签，在「本地分类」中按标签查看。

- 只有当前账号已经正式收藏的漫画可以打标签。漫画原有标签和自定义标签分开显示。
- 在客户端确认取消收藏后，会移除该账号对应的分类记录。其他漫画仍在使用的标签会保留，最后一次关联解除后才清理。
- 收藏夹支持单本取消，也能勾选封面批量取消。正式收藏的勾选只在当前页有效，翻页后清空。

例如，账号 A 给同一本漫画加了「待看、系列」，账号 B 加了「系列、推荐」。总览合并显示「待看、系列、推荐」，切换到单个账号仍保留各自的标签。

### 临时收藏与正式收藏分开

从星标菜单选择「加入临时收藏」，无需登录。临时清单在本机账号间共享，不占官方收藏额度，不提供自定义标签。支持搜索、跨页勾选和批量移除。移除只修改本地清单，不会取消正式收藏或删除已下载文件。

## 阅读与画廊

| 想做什么 | 如何操作 |
| --- | --- |
| 看清漫画细节 | 按住 **Ctrl** 滚动滚轮。放大后按住鼠标左键拖动，点击缩放比例复位。上下滚动和左右翻页模式均可用。 |
| 放大低分辨率页面 | 点击「超分 ×2」，通过本机 Vulkan 和 Waifu2x 处理当前页。失败时继续显示原图。 |
| 调整小说字号 | **Ctrl + 滚轮** 调到 12–40 px，行距和换行同步调整。点击字号复位。 |
| 保存一页 | 右键指定图片，选择收藏到画廊、保存图片或裁剪另存。保存时取超分前的页面，裁剪会新建 PNG 副本。 |
| 找回出处 | 在公共画廊中打开图片，点击「来源漫画」。方向键切换图片，支持缩放和拖动。 |
| 继续阅读 | 章节目录标出已读、已下载、已导出等状态，打开时定位当前章节。本地阅读历史可保留 500、1,000 或 1,500 本。 |

超分适用于支持 Vulkan 的设备，可处理在线页面、本地图片和 CBZ 中的静态 JPEG、PNG、WebP。单张图片上限为 32 MiB、400 万像素、单边 8,192 像素。超分只改变阅读显示，下载和导出文件不会被重写。

## 搜索和界面

- 在搜索页用「＋ 包含」「－ 排除」组合条件，或手动读取当前账号的官方收藏标签。带加减条件的搜索走官方语法，普通多词搜索仍可开启多标签精确匹配。
- 在「配置 → 界面」开启黑暗模式。收藏卡片可选自动、每行 8 本或 5 本，列表支持原尺寸、1.5 倍和 2 倍。
- 在「配置 → 空间」按下载、导出来源分页查看漫画占用，方便找出占用较大的条目。

## 数据与备份

**跨账号可见的内容包括收藏总览、临时收藏和画廊。** 同一台电脑上使用同一 Windows 用户的其他账号窗口也能查看这些内容。

| 入口 | 可迁移的内容 | 导入行为 |
| --- | --- | --- |
| 收藏总览 → 导出档案 | 去重后的漫画、来源账号、收藏关系、漫画标签和各账号的自定义标签 | 合并到总览，保留来源归属。不会替你登录、写入官方收藏或覆盖当前账号的本地标签库。 |
| 临时收藏 → 导出原版备份 | 临时收藏、单一分组、当前账号已建立的全部收藏索引、漫画标签缓存 | 可导入原版收藏、临时收藏和分组 JSON。预览后按 JM 编号追加到临时清单。分组会合并，漫画标签缓存只支持导出。 |
| 画廊 → 导出画廊 ZIP | 图片、裁剪副本和来源索引 | 可读 ZIP 或含 `index.json` 与 `images` 的备份文件夹。已存在的条目会跳过。上游按页去重的客户端可能跳过同页的裁剪副本。 |

这些导出文件各自独立。收藏总览档案不包含画廊、临时收藏、登录配置或阅读进度。临时收藏只保存书目，离线阅读请先下载正文。

> **隐私提醒**　收藏档案和画廊备份可能包含账号 UID、收藏记录及图片。请勿公开上传备份、应用数据目录、登录配置、Cookie 或未脱敏的日志。程序运行时在当前 Windows 用户的 AppData 中保存数据。

## 从源码构建

公开开发分支为 `refine`，`main` 保留 Fork 时的上游代码。此分支只提供 Windows x64 桌面构建。使用 Node.js 22 LTS、pnpm 9.5.0、Rust stable MSVC、Visual Studio C++ 构建工具和 Windows SDK。环境准备可参考 [Tauri Windows 指南](https://v2.tauri.app/start/prerequisites/#windows)。

```powershell
git clone --branch refine https://github.com/1chh1/JMComic-Shelf-Refine.git
Set-Location JMComic-Shelf-Refine
pnpm install --frozen-lockfile
powershell.exe -NoProfile -File .\scripts\build-windows.ps1
```

构建产物位于 `src-tauri\target\release\jmcomic-shelf.exe`。构建脚本锁定依赖并替换本机 Rust 路径。首次构建会下载固定版本的 Waifu2x 压缩包并校验 SHA-256。也可以将环境变量 `JM_SHELF_WAIFU_ARCHIVE` 指向同一版本的原始发行压缩包。

## 项目来源与许可

Refine 基于 [Slumber999/JMComic-Shelf 的上游提交 5559bb4](https://github.com/Slumber999/JMComic-Shelf/commit/5559bb4ceea9825f6e3f28afb8978891abf50978)，选择性适配后续更新。版本号独立于上游。感谢 [lanyeeee/jmcomic-downloader](https://github.com/lanyeeee/jmcomic-downloader) 的原始工作。

项目源代码沿用 [MIT 许可证](LICENSE)。超分使用 [waifu2x-ncnn-vulkan](https://github.com/nihui/waifu2x-ncnn-vulkan)、[ncnn](https://github.com/Tencent/ncnn) 和 [waifu2x](https://github.com/nagadomi/waifu2x)。相关许可见 [licenses](licenses/)。

本项目由社区独立维护，与平台官方无隶属关系。在线功能可能随服务端变化而失效。请遵守所在地法律、平台规则及作品授权范围。
