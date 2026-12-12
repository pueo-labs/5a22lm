# Picture Letters on a computer

Save a print with X in Picture Letters or its turntable edition. Close the emulator so it finishes writing the battery, then work on a copy of the 2,048-byte `.srm`. An emulator save state contains more than battery RAM and will not work here.

```sh
"$cli" save export picture.srm postcards
"$cli" save import postcards/gallery.t4s restored.srm
cmp picture.srm restored.srm
```

Use a new export directory and a new restore filename. Neither command overwrites an existing destination. Both run offline without a ROM, model, emulator or additional library. The directory contains one set of files per saved print, newest first.

| File | Purpose |
| --- | --- |
| `card-1.png` | The 256 by 192 artwork, with the caption and controls cropped out. |
| `card-1.txt` | The complete caption bytes, including any part that did not fit on screen. No newline is added. |
| `card-1.srm` | A separate battery with just this print and its caption. To open it, use a separate copy of the cartridge with this battery, boot and press Y. |
| `gallery.t4s` | Private backup of the whole battery. Import restores the original bytes, including the other journal page and any unused space. |

**Share only the files you mean to share.** The PNG contains no caption. The single-card battery includes the selected caption and zeros the other slots, unused caption space and second page. The backup can contain previous cards and deleted text. Editing a PNG or caption does not change a battery. Import accepts only the backup.

## Cartridge layout

The [native writer and reader](../src/picture_gallery.inc) use two 1,024-byte pages at offsets 0 and 1,024. All multibyte fields are little endian. The cartridge invalidates the inactive page first and writes its commit marker last.

| Page offset | Bytes | Value |
| --- | --- | --- |
| 0 | 1 | Commit marker `$A7` |
| 1 | 1 | Format version 1 |
| 2 | 2 | Generation modulo 65,536 |
| 4 | 1 | Occupied count from 1 to 3 |
| 5 | 774 | Three 258-byte records in reverse save order |
| 779 | 2 | CRC-16/CCITT over bytes 1 through 778, initial `$FFFF`, polynomial `$1021`, no reflection or final XOR |
| 781 | 243 | Unused |

Each record starts with caption length (1 to 64) and palette (0 or 1), then 64 bytes of caption storage and 192 ink indices (0 to 3) in 16 columns and 12 rows. Each cell covers 16 by 16 pixels. Only occupied records are interpreted. The CRC covers all three records.

The reader rejects pages with invalid metadata, checksums or occupied records. If both pages are valid it selects the second only when its generation immediately follows the first, including wrap from 65,535 to zero. Otherwise the first wins. An empty battery or two broken pages produce an error before export.

The host backup begins with the ASCII bytes `T4SNES-PICTURE-1` and one LF, then the 32-byte binary SHA-256 digest of the battery followed by the battery itself. Import checks the length, tag, digest and gallery before creating the output file. SHA-256 detects accidental changes. It cannot identify who made a save.

## Replay evidence

The picture benchmark saves four prints on one cartridge, exports the journal, restores it byte for byte and cold-boots the middle retained print alone. It compares the rendered artwork with the emulator viewport at rows 16 through 207. The same per-channel tolerance of eight as the cartridge screen test accommodates the cores' five-bit color expansion. The reader is also checked against an interrupted write and damaged pages. These are emulator tests. Other games use different formats.
