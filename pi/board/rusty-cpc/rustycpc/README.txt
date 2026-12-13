Rusty CPC - Raspberry Pi SD card

This partition (RUSTYCPC) holds everything the emulator reads and writes.
It opens on any PC (Windows, macOS, Linux).

BEFORE THE FIRST START
----------------------
1. Write the image to the SD card with Raspberry Pi Imager.
2. Remove the card and put it back into the PC: two drives
   appear, BOOT and RUSTYCPC. Do not change BOOT.
   (If Windows offers to format a drive, decline.)
3. The CPC ROMs are included (with the permission of Amstrad):
   nothing to copy. To use your own, see roms/README.txt.
4. If you wish, copy your disks into disks/, your tapes
   into tapes/ and your cartridges into cartridges/.
5. Eject the card safely (right click > Eject), put it into
   the Raspberry Pi and plug it in: the CPC starts.

Before the first start, the partition is 64 MB. On the first
start, it grows to fill the whole card, without erasing
anything you copied onto it.

THE FOLDERS
-----------
  roms/         your ROMs (replace the included ones; expansion ROMs)
  cartridges/   .cpr cartridges
  disks/        .dsk disks (and .zip archives)
  tapes/        .cdt / .tzx tapes
  snapshots/    .sna snapshots
  screenshots/  screenshots (F3)
  config.ini    settings (written by the emulator)
  wifi.txt      Wi-Fi network: see wifi-example.txt

To power off, use the menu (F12) > System > Shut down.
To measure the start-up time, create an empty file named bootlog.
