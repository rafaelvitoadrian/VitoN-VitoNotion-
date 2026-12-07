## VitoNotion untuk Windows

VitoNotion adalah editor catatan desktop berbahasa Indonesia yang berjalan secara lokal. Rilis ini menyediakan satu executable Windows x64.

1. Unduh `VitoNotion-windows-x64.exe` dari bagian **Assets**.
2. Letakkan file di folder yang bisa Anda tulisi, lalu jalankan.
3. Gunakan menu cadangan dan pemulihan untuk menyimpan atau memindahkan ruang kerja lewat ZIP.

### Yang baru di v0.1.1

- Sidebar terang menampilkan daftar halaman dan pencarian, dengan tombol halaman baru di bawah.
- Ruang dokumen terpusat menampilkan blok sebagai bagian dari halaman. Tombol sisipkan dan menu blok berada di sisi kiri setiap blok.
- Ekspor dan impor tersedia melalui menu **Cadangan ZIP** di bilah atas.

### Isi aplikasi

- Buat halaman dan susun kontennya dengan editor blok.
- Simpan ruang kerja ke SQLite lokal.
- Ekspor dan impor ruang kerja sebagai ZIP.
- Model ruang kerja dan penyimpanan terpisah dari antarmuka sebagai dasar untuk sinkronisasi di masa depan.

File `VitoNotion-windows-x64.exe.sha256` berisi checksum unduhan. Untuk menghitung checksum melalui PowerShell, jalankan `Get-FileHash .\VitoNotion-windows-x64.exe -Algorithm SHA256` dan cocokkan hasilnya dengan file checksum.
