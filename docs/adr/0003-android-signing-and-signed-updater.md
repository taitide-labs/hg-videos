# 采用正式签名密钥与 GitHub Release 签名更新清单

Status: accepted

Android 覆盖升级高度依赖稳定的发布签名指纹，而桌面端免商店分发需要可验证完整性的在线更新链路。我们在首个发布周期即生成专用 Android Release Keystore 与 NSH Ed25519 更新密钥对，私钥仅通过 `gh secret` 注入仓库且绝不入库，公钥写入应用配置，并在发布流水线中通过 `nsh update-manifest` 生成 `latest.json` 及 `.sig` 签名清单随 Release 发布。

## 备选方案

- **仅桌面端启用在线更新、Android 暂用调试签名**：调试签名 APK 无法在后续换签后无损覆盖升级，会导致用户本地追剧与观影进度丢失。

## 影响

- `.github/workflows/release.yml` 必须使用 `${{ github.repository }}` 等动态占位符，严禁硬编码仓库名称，并通过 `zizmor` 与 `jactionlint` 静态审计。
- 客户端 `nsh.json` 须显式配置 `updater` 公钥与最小权限 `capabilities.network` 白名单，防止越权外联。
