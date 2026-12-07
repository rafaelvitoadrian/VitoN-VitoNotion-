# VitoNotion

**Catatan, rencana proyek, dan wiki pribadi dalam satu aplikasi Windows yang bisa dibawa ke mana saja.**

[Unduh untuk Windows](https://github.com/rafaelvitoadrian/VitoN-VitoNotion-/releases/latest) · [Cara pakai](#cara-pakai) · [Arsitektur](docs/architecture.md)

[![CI](https://github.com/rafaelvitoadrian/VitoN-VitoNotion-/actions/workflows/ci.yml/badge.svg)](https://github.com/rafaelvitoadrian/VitoN-VitoNotion-/actions/workflows/ci.yml)
[![Windows Release](https://github.com/rafaelvitoadrian/VitoN-VitoNotion-/actions/workflows/release.yml/badge.svg)](https://github.com/rafaelvitoadrian/VitoN-VitoNotion-/actions/workflows/release.yml)

![VitoNotion menampilkan halaman contoh Rencana proyek dengan daftar halaman, blok teks, dan daftar tugas](docs/screenshot.png)

## Cara pakai

1. Unduh `VitoNotion-windows-x64.exe` dari [halaman rilis](https://github.com/rafaelvitoadrian/VitoN-VitoNotion-/releases/latest).
2. Taruh EXE di folder yang bisa ditulis, misalnya `Documents\VitoNotion` atau flash drive.
3. Buka EXE dan pilih **Halaman baru**. Aplikasi otomatis membuat `vitonotion.sqlite3` di samping EXE.

Satu EXE cukup untuk menjalankan aplikasi di Windows 10/11 x64. Setelah Anda membuat catatan, bawa juga file SQLite jika ingin pindah perangkat. Tutup aplikasi sebelum menyalin file SQLite, atau pindahkan data lewat cadangan ZIP. Pengeditan dan cadangan berjalan offline tanpa akun atau layanan backend.

## Menulis dan menyimpan

- **Halaman** dapat dicari berdasarkan judul dan isi. Tambahkan sampul PNG atau JPEG untuk membedakan halaman.
- **Blok** mencakup teks, tiga tingkat judul, daftar poin dan bernomor, daftar tugas, kutipan, sorotan, teks lipat, kode, tautan, gambar, dan pemisah. Klik pegangan titik di kiri blok, lalu pilih **Ubah jenis blok**. Tombol **+** di sampingnya menyisipkan blok baru.
- **Susun ulang** dengan menarik pegangan blok atau memilih **Naikkan blok** dan **Turunkan blok** dari menu pegangan. Tekan `Ctrl+/` untuk membuka pemilih blok atau `Ctrl+Enter` untuk menambah blok di bawah blok teks yang aktif.
- **Simpan** berlangsung otomatis setelah jeda singkat saat mengetik. `Ctrl+S` menyimpan langsung. Jika jendela lain sudah menyimpan revisi baru, aplikasi mencegah penimpaan dan menawarkan kesempatan mengekspor perubahan Anda.

## Cadangkan dan pulihkan

Pada menu **Cadangan ZIP**, pilih **Ekspor ZIP** untuk membuat salinan seluruh ruang kerja, termasuk gambar. Gunakan nama baru untuk setiap cadangan. Pilih **Impor ZIP** untuk menambahkan halaman dari cadangan atau mengganti seluruh ruang kerja setelah konfirmasi.

Format ZIP berisi satu `workspace.json` berversi. Aplikasi memvalidasi isi dan ukurannya sebelum menyimpan perubahan ke SQLite. Batas data JSON ruang kerja adalah 64 MiB. Setiap gambar dibatasi 8 MiB dan 4096 piksel per sisi. Cadangan ZIP tidak dienkripsi. Siapa pun yang memiliki file cadangan dapat membaca isinya.

## Pengembangan

Jalankan dengan Rust stable dan, pada Windows, Visual Studio Build Tools dengan dukungan C++.

```sh
cargo run --locked
cargo run --locked -- --demo
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
```

Mode `--demo` membuka contoh di direktori sementara. Screenshot README diambil dari aplikasi desktop Linux yang menjalankan mode ini. CI memeriksa Linux dan Windows. Tag versi seperti `v0.1.0` memicu build Windows x64, pemeriksaan executable, dan publikasi EXE beserta checksum SHA-256.

VitoNotion adalah implementasi baru dalam Rust dengan [LilNotion](https://github.com/brandonfang/lilnotion) sebagai referensi fitur editor. Penyimpanan lokal memakai SQLite. Model dokumen dan kontrak penyimpanan disiapkan untuk pengembangan kolaborasi pada tahap berikutnya. [Rancangan arsitektur](docs/architecture.md)
