import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";
import path from "path";

// Vite 构建配置：供 Tauri v2 开发服务器与生产打包使用（端口 1421 与 clash-pill 的 1420 隔离）
export default defineConfig(async () => ({
  plugins: [react(), tailwindcss()],
  resolve: {
    alias: {
      "@": path.resolve(__dirname, "src"),
    },
  },
  // 防止 Vite 清空 Rust 编译输出的终端日志
  clearScreen: false,
  server: {
    // 显式绑定 IPv4 127.0.0.1，避免 Node 新版绑定 ::1 与 Tauri CLI 探测 IPv4 错位导致卡在 Waiting
    host: "127.0.0.1",
    port: 1421,
    strictPort: true,
    watch: {
      // 忽略 Rust 源码目录，避免后端文件变动触发前端热重载
      ignored: ["**/src-tauri/**"],
    },
  },
}));
