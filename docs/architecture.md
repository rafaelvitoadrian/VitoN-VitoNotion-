# Arsitektur VitoNotion

VitoNotion menjalankan editor native di satu proses. Saat offline, `SqliteStore` menyimpan data ke `vitonotion.sqlite3` di folder EXE. Ekspor dan impor berjalan di dalam aplikasi.

| Bagian | Tanggung jawab |
| --- | --- |
| `model.rs` | Halaman, blok, gambar, UUID, dan validasi dokumen |
| `app.rs` | Editor desktop, pencarian, penjadwalan simpan, dan konfirmasi pemulihan |
| `store.rs` | Kontrak `WorkspaceStore`, penyimpanan SQLite, versi skema, dan pemeriksaan konflik revisi |
| `backup.rs` | Arsip ZIP berversi dan pembacaan cadangan tanpa mengekstrak file |

## Penyimpanan dan pemulihan

Skema SQLite versi 1 memakai satu baris dengan revisi dan snapshot JSON ruang kerja. Setiap penulisan mensyaratkan revisi yang terakhir dibaca oleh editor. SQLite menulis snapshot baru secara atomik. Impor memeriksa versi, ukuran, dan isi cadangan, lalu menyimpan hasilnya sebagai satu revisi. Jika penulisan gagal, editor mempertahankan salinan sebelumnya di memori.

Arsip ZIP versi 1 berisi satu file `workspace.json` dengan bidang `format_version` dan `workspace`. Model memakai UUID untuk identitas halaman dan blok. Gambar tertanam sehingga gambar ikut pindah dengan cadangan. Pada impor dengan pilihan **Tambahkan**, UUID yang bertabrakan diganti agar halaman baru bisa berdampingan dengan halaman yang sudah ada.

## Jalur menuju kolaborasi

API penyimpanan saat ini menerima model dokumen dan revisi yang diharapkan. Pertahankan UUID sebagai identitas lintas perangkat dan tambahkan API jaringan pada batas penyimpanan. Jalankan sinkronisasi jaringan di luar thread antarmuka. SQLite dapat berperan sebagai cache offline dan sekumpulan perubahan yang masih menunggu sinkronisasi.

Untuk tahap awal server, gunakan otorisasi per ruang kerja dan revisi kondisional, misalnya `ETag` dengan `If-Match`. Setelah itu tambahkan perubahan per halaman atau blok agar pengguna tidak perlu mengirim seluruh snapshot. Tentukan cara menyelesaikan perubahan simultan sebelum menambahkan pengeditan real-time. Data pengguna dan sesi hanya diperlukan ketika kolaborasi ditambahkan. Cadangan ZIP berversi dapat menjadi jalur migrasi workspace lokal pertama ke server.
