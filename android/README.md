# YuanHub 安卓客户端

点击桌面的 YuanHub 后，`com.yuanhub.MainActivity` 用 Android System WebView 显示 APK 内置的 Vue 页面，首次启动即可打开应用。登录和云端数据需要联网。网页版和安卓版共用 `frontend/` 源码；要让已安装的安卓版获得页面更新，需要分发新版 APK。

## 构建调试 APK

使用 Node.js 22 或更高版本、JDK 21 和 Android SDK Platform 36。最低设备版本为 Android 7.0（API 24）。从仓库根目录运行：

```sh
npm --prefix frontend ci
npm --prefix android ci
npm --prefix android run sync
cd android/native
./gradlew assembleDebug
```

产物为 `android/native/app/build/outputs/apk/debug/app-debug.apk`。在 Android Studio 中打开 `android/native/`。修改 Vue 页面或 Capacitor 配置后，先重新执行 `npm --prefix android run sync` 再构建。

## 页面和数据

`build:android` 把 Vue 页面和静态资源写入 `android/dist/`，`cap sync` 将它们复制到原生工程。WebView 使用玩家站的 HTTPS 域名作为这些本地资源的来源，站内链接仍保留可分享的网址。远端 API 默认使用 `https://api-hub.maayuan.com`，构建时可用 `VITE_API_BASE` 覆盖。安卓构建关闭 PWA 的 Service Worker，返回键沿用页面历史记录。

## 桌面小组件

长按桌面，在小组件列表找到 YuanHub 的「活动倒计时」，选「代号鸢」或「如鸢」后添加。默认 4×2，左侧突出卡池，右侧显示最多三项日程。缩至 2×2 时显示聚焦卡与下一项，拉到 4×3 时显示通栏卡池，并按桌面可用高度显示最多五项日程和活动进度。界面随系统切换浅色和深色。点击小组件打开 App 中对应游戏的活动日历。

需要在安卓版登录并具备内测资格。添加后会尝试联网更新，随后由系统约每三小时安排一次联网更新，每次重绘用本地缓存重算倒计时。断网时保留上次更新结果。看到「打开 App 后更新」时，进入 App 恢复登录态。退出登录或切换用户会清除原会话和缓存。系统省电设置可能延迟更新。

卡池 UP 头像取自公开密探图鉴，按游戏和密探名称匹配。暂时获取不到时显示名字首字。调试版配置菜单中的「演示数据」可离线预览四条样例，无需登录。

## 从 TWA 调试版升级

包名沿用 `com.yuanhub`，当前 `versionCode` 为 `2`。覆盖安装需要使用原 APK 的同一签名。若旧调试包使用本工作区的 `.dev/android-twa/android-user/debug.keystore`，在执行 Gradle 命令前将 `ANDROID_USER_HOME` 指向该目录即可复用调试签名。

WebView 使用应用自己的存储。首次进入新版需要重新登录，浏览器里的本地草稿仍可从原浏览器打开。
