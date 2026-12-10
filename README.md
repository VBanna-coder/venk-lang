# 🚀 Venk Language (Beta v0.0.3)

> A modern, high-performance programming language designed for 2D/3D game development, networking, and custom web browsers — built with Rust.

![Version](https://shields.io)
![Rust](https://img.shields.io/badge/backend-Rust-orange)
![License](https://img.shields.io/badge/license-MPL--2.0-green)

**Venk** combines an elegant, readable syntax inspired by Rust and Python with native execution speed. Built from the ground up in Rust, Venk gives you an out-of-the-box toolkit to build 2D/3D games, multiplayer servers, and even full-featured desktop web browsers without complex setups.

---

## 🌟 Why Venk?

*   ⚡ **Fast Rust Runtime:** Powered by a native tree-walking interpreter with zero-setup execution and interactive REPL.
*   🎮 **Built-in 2D/3D Engine (`gfx`, `vek3d`, `rvenk`):** Powered by **Raylib 5.5**, featuring 2D sprites, shaders, UI controls, 3D cameras, point lights, particle systems, skeletal animations, and raycasting.
*   🌐 **Native Browser Engine (`bvenk`):** Build desktop web browsers and hybrid HTML/UI apps by combining **WebView2** with a custom **Raylib** interface (tabs, address bar, JS injection).
*   🔌 **Networking & Multiplayer (`nvenk`):** Built-in non-blocking **WebSocket** client/server for multiplayer games and an embedded **HTTP** server for hosting web pages directly from Venk.
*   🌍 **Procedural World Generation:** Built-in 2D Value Noise and Fractal Brownian Motion (FBM) for generating terrain, elevation, moisture, and biomes.
*   🖥️ **Built-in Graphical IDE:** Write, edit, and run your scripts with live console output right inside the built-in IDE (`venk ide`).
*   📦 **One-Click `.exe` Bundling:** Compile your entire game or browser into a standalone Windows executable using `venk build app.venk` (automatically hides the console window).

---

## 🆕 What's New in v0.0.3

*   **`bvenk` Module (WebView2 + Raylib UI):** Embed real web rendering inside Raylib windows with built-in tab management (`bvenk::draw_browser_ui`), URL navigation, raw HTML loading, and JavaScript execution.
*   **`nvenk` Module (WebSockets & HTTP):** Create real-time multiplayer servers (`nvenk::ws_server_start`, `nvenk::ws_server_poll`) and serve HTML over HTTP (`nvenk::http_serve_html`).
*   **Graphical IDE & Standalone `.exe` Builder:** Added `venk ide` editor and `venk build` standalone executable packager.

---

## 💻 Quick Examples

### 1. Create a Web Browser in 15 Lines (`bvenk`)
```venk
fn main() {
    init_window(1280, 800, "Venk Browser");
    set_window_resizable();
    set_fps(60);

    let tab = bvenk::create("https://vbanna-coder.github.io/venk-lang/", 90);

    while not should_close() {
        begin_drawing();
        clear(32, 33, 36);
        bvenk::draw_browser_ui(tab);
        end_drawing();
    }

    close_window();
}
```

### 2. 2D Game Window (`gfx`)
```venk
fn main() {
    init_window(800, 600, "My First Venk Game");
    set_fps(60);

    while not should_close() {
        begin_drawing();
        clear(24, 25, 28);
        text("Welcome to Venk v0.0.3!", 250, 280, 28, 100, 200, 255);
        end_drawing();
    }

    close_window();
}
```

---

## 📦 Standard Library Modules

| Module | Prefix | Description |
| :--- | :--- | :--- |
| **2D Graphics & UI** | *Core / `gfx`* | Windows, sprites, fonts, shapes, 2D camera, collisions, audio, GUI widgets |
| **3D Engine** | `vek3d_` | 3D vectors, FPS/3rd-person cameras, models, animations, particles, physics |
| **Raw Raylib** | `rvenk::` | Direct low-level bindings to Raylib FFI functions |
| **Browser Engine** | `bvenk::` | WebView2 integration, multi-tab Raylib UI, HTML loading, JS evaluation |
| **Networking** | `nvenk::` | WebSocket client & multiplayer server, HTTP HTML server |
| **System & OS** | `pvenk_` | File system operations, directories, regex engine, date/time formatting |
| **Web & JSON** | `jvenk_` | JSON serialization, HTTP GET/POST client, URL encoding/decoding |
| **Game Utilities** | `gdvenk_` | 2D vector structs, stopwatches/timers, event bus signals |
| **Low-Level & Threads** | `cppvenk_` | Simulated heap memory, OS syscalls, multi-process spawning, thread-safe queues |
| **Lua Compatibility** | `lvenk_` | Lua-style pattern matching, table manipulation, math helpers |

---

## 🚀 Quick Start

### Installation (Windows)
1. Go to the [Releases page](https://github.com/VBanna-coder/venk-lang/releases) and download **Venk Beta v0.0.3**.
2. Download `venk.exe` and `raylib.dll` and place them in the same folder.
3. Open your terminal (CMD or PowerShell) in that folder:
   * Run `venk.exe` to start the interactive console (**REPL**).
   * Run `venk.exe ide` to launch the **Graphical IDE**.
   * Run `venk.exe run script.venk` to execute a script.
   * Run `venk.exe build script.venk` to compile your script into a standalone `.exe`.

---

## 🔗 Links & Resources

*   🌐 **Official Website & Live Sandbox:** [vbanna-coder.github.io/venk-lang](https://vbanna-coder.github.io/venk-lang/)
*   📖 **Cheat Sheet & API Reference:** See `syntaxes/Venk_CheatSheet.txt`
*   📄 **License:** [MPL-2.0](LICENSE)
