# x360iso

Turns Xbox 360 disc installs, made by a console on a USB drive, into ISO files. Crossbar uses it for **Load Games from USB**.

    x360iso list E:\                show what is on the USB drive
    x360iso convert E:\ D:\Games    make ISO files
    x360iso check D:\Games          check every finished ISO again

It only reads from the USB drive. Every 4 KB block is checked against the checksums the console stored, and each finished ISO is read back and compared. The checksums are kept in `x360iso-checksums.tsv`.

The ISO holds the game partition only, which is what emulators need, so it does not match Redump's checksums.
