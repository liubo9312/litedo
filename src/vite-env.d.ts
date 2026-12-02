/// <reference types="vite/client" />

// Rust 端创建窗口时注入：这一份页面在哪个窗口里（main 或 calendar）。
interface Window {
  __LITEDO_WINDOW?: string
}
