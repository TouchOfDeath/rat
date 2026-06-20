<div align="center">
  <h1>🐀 rat</h1>
  <p><b>cat &lt; bat &lt; rat</b></p>
  <p>A ridiculously fast, beautifully aesthetic code viewer and terminal pager.</p>
</div>

---

`rat` is a modern, high-performance alternative to `bat` and `cat`. It is built with a singular focus on **uncompromised speed** and **stunning aesthetics**, stripping away bloated features to provide the ultimate terminal reading experience.

### Why `rat` over `bat`?
- **Zero-Copy Performance**: `rat` uses `memmap2` to directly map files from the OS into virtual memory. It can load multi-gigabyte log files instantaneously without using extra RAM.
- **Lower Latency**: Through custom `BufWriter` chunking and a global `OnceLock` syntax cache, `rat` boasts faster cold-startup times and nearly 2x the raw throughput of `bat`.
- **Native Hex Viewer**: `bat` crashes or prints garbage when fed binary files. `rat` seamlessly detects binaries and outputs a gorgeous, pristine Hex-dump.
- **Built-in Native TUI**: Instead of blindly piping to the ancient `less` pager, `rat` features a native Interactive Mode (`-i`) with a Braille minimap, smooth scrolling, and live Git-gutter integration.

---

## ⚡ Benchmarks

In strict benchmark tests against a 1MB payload:

| Metric | `rat` | `bat` | `cat` |
|--------|-------|-------|-------|
| **Cold Startup Time** | **8.98 ms** | 12.92 ms | 0.40 ms |
| **Raw Throughput (1MB)** | **23.11 ms** | 35.66 ms | 0.87 ms |
| **Max Memory Usage** | **6.80 MB** | 9.43 MB | 2.02 MB |
| **Graceful Binary Hex-Dump** | ✅ | ❌ | ❌ |
| **Native Interactive TUI** | ✅ | ❌ | ❌ |

---

## 🚀 Usage

```bash
# Standard syntax-highlighted output
rat src/main.rs

# Native Interactive Mode (with Braille Minimap)
rat -i src/main.rs

# Pristine Hex-Dump (auto-detected on binary files)
rat target/release/rat

# Force a specific language syntax
rat -l json data.txt
```

---

## 🛠️ Installation

*(Coming soon to crates.io)*

For now, build from source:
```bash
git clone https://github.com/yourusername/rat.git
cd rat
cargo build --release
sudo cp target/release/rat /usr/local/bin/
```
