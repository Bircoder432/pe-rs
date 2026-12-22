# pe-rs

A minimalistic, fast, and server-side rendered personal site/blog built with Rust.

## Features

- **Blazing Fast**: Built with [Axum](https://github.com/tokio-rs/axum) and [Tokio](https://tokio.rs/).
- **Server-Side Rendering**: HTML is generated on the server using [Maud](https://maud.lambda.xyz/), resulting in zero JavaScript framework overhead.
- **Djot Support**: Posts are written in [Djot](https://djot.net/), a modern, lightweight markup language, parsed efficiently via [jotdown](https://crates.io/crates/jotdown).
- **Syntax Highlighting**: Code blocks are highlighted on the server using [Syntect](https://crates.io/crates/syntect).
- **Hot Reloading**: Changes to `config.toml`, `posts/`, `static/`, and `wallpapers/` are detected and applied automatically without restarting the server.
- **Open Graph & Twitter Cards**: Automatic generation of social media preview metadata for every post.
- **Wallpaper Theming**: The color palette is derived from a wallpaper (Material You / matugen-style, computed server-side with [material-color-utilities-rust](https://crates.io/crates/material-color-utilities-rust)). Visitors pick a wallpaper in the header — no light/dark toggle, the wallpaper *is* the theme.
- **Docker Ready**: Multi-stage Dockerfile and `docker-compose.yml` for easy deployment.

## Quick Start

### Local Development

1. Clone the repository:
   ```bash
   git clone https://github.com/bircoder432/pe-rs.git
   cd pe-rs
   ```
2. Create a `.env` file (copy from `.env.example`):
   ```env
   LISTEN_ADDR=127.0.0.1
   LISTEN_PORT=6769
   RUST_LOG=info
   ```
3. Run the server:
   ```bash
   cargo run
   ```
4. Open [http://127.0.0.1:6769](http://127.0.0.1:6769) in your browser.

### Docker Deployment

1. Ensure you have Docker and Docker Compose installed.
2. Build and start the container:
   ```bash
   docker compose up --build -d
   ```
3. The site will be available at `http://localhost:6769` (or the port specified in your `.env`).

## Project Structure

```text
.
├── Cargo.toml          # Rust dependencies and project metadata
├── config.toml         # Site configuration (texts, links, projects, theme)
├── docker-compose.yml  # Docker Compose configuration
├── Dockerfile          # Multi-stage Docker build file
├── posts/              # Djot markdown files for blog posts
├── wallpapers/         # Images the visitor can pick as the color theme
├── src/
│   ├── config.rs       # Configuration parsing and hot-reloading logic
│   ├── main.rs         # Axum router and request handlers
│   ├── palette.rs      # Wallpaper → source color → CSS variables (server-side matugen)
│   └── posts.rs        # Djot parsing, syntax highlighting, and post caching
└── static/
    └── style.css       # Minimalist CSS styles
```

## Wallpaper Theming

1. Drop images (png / jpg / jpeg / webp) into `wallpapers/`. The directory is
   hot-reloaded: each image is thumbnailed, quantized, and scored to get a
   source color, which is expanded into a Material 3 scheme (`content` variant
   by default — see `[theme]` in `config.toml`).
2. The header has a wallpaper picker (no JavaScript). Choosing one sets a
   `wall` cookie via `?wall=…` and every page renders with that palette.
3. There is no light/dark switch: the site always uses the fixed mode from
   `[theme] dark = true|false` with colors derived entirely from the wallpaper.
   When `wallpapers/` is missing or empty, the site falls back to the old
   teal accent.

## Configuration

Edit `config.toml` to customize your site's content, navigation, contacts, projects, and the theme (`[theme]`): the matugen scheme variant, dark/light base, and the default wallpaper. The file is hot-reloaded, so changes take effect immediately.

## License

MIT
