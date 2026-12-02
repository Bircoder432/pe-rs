# pe-rs

A minimalistic, fast, and server-side rendered personal site/blog built with Rust.

## Features

- **Blazing Fast**: Built with [Axum](https://github.com/tokio-rs/axum) and [Tokio](https://tokio.rs/).
- **Server-Side Rendering**: HTML is generated on the server using [Maud](https://maud.lambda.xyz/), resulting in zero JavaScript framework overhead.
- **Djot Support**: Posts are written in [Djot](https://djot.net/), a modern, lightweight markup language, parsed efficiently via [jotdown](https://crates.io/crates/jotdown).
- **Syntax Highlighting**: Code blocks are highlighted on the server using [Syntect](https://crates.io/crates/syntect).
- **Hot Reloading**: Changes to `config.toml`, `posts/`, and `static/` are detected and applied automatically without restarting the server.
- **Open Graph & Twitter Cards**: Automatic generation of social media preview metadata for every post.
- **Theming**: Built-in light/dark mode toggle with system preference detection.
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
├── config.toml         # Site configuration (texts, links, projects)
├── docker-compose.yml  # Docker Compose configuration
├── Dockerfile          # Multi-stage Docker build file
├── posts/              # Djot markdown files for blog posts
├── src/
│   ├── config.rs       # Configuration parsing and hot-reloading logic
│   ├── main.rs         # Axum router and request handlers
│   └── posts.rs        # Djot parsing, syntax highlighting, and post caching
└── static/
    └── style.css       # Minimalist CSS styles
```

## Configuration

Edit `config.toml` to customize your site's content, navigation, contacts, and projects. The file is hot-reloaded, so changes take effect immediately.

## License

MIT
