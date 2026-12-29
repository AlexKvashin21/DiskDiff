<img src="assets/logo.svg" width="72" alt="DiskDiff">

# DiskDiff for Windows

![Windows 10 / 11](assets/badges/windows.svg) ![Portable EXE](assets/badges/portable.svg) ![100% Offline](assets/badges/offline.svg) [![License MIT](assets/badges/license.svg)](LICENSE)

**English** · [Русский](README.ru.md)

DiskDiff shows where your disk space went. Take two snapshots of local drives or a folder, compare them, and find the files that grew, shrank, appeared or disappeared.

Runs on **Windows 10 and 11 (x64)**. Scanning and comparison work offline. You start each scan yourself. DiskDiff installs no services or scheduled tasks and never cleans up your files automatically.

![DiskDiff analytics comparing two sample snapshots](assets/screenshots/analytics-en.png)

## Download and run

1. Open the [latest DiskDiff release on GitHub](https://github.com/AlexKvashin21/DiskDiff/releases/latest).
2. Under **Assets**, download **DiskDiff.exe**. This is the only file you need.
3. Save it in a folder you can write to and double-click it. No installation is required.

When Windows asks for administrator permission, choose **Yes** to scan more folders or **No** to continue with limited access. Choose the same option for both scans.

## Compare two snapshots

1. Choose **Storage folder** and select where to save your snapshots. For example, when scanning `C:\`, save them to `D:\Snapshots`.
2. Select **New snapshot**, choose drives or a folder, and start the scan. Use the star to mark a baseline.
3. When you want to see what changed, scan the same drives or folder again.
4. Choose the earlier scan under **Original snapshot** and the later one under **Comparison snapshot**. Click **Compare**.

| Snapshot selection | File changes |
| --- | --- |
| [![Snapshot selection](assets/screenshots/snapshots-en.png)](assets/screenshots/snapshots-en.png) | [![File changes](assets/screenshots/files-en.png)](assets/screenshots/files-en.png) |

## Explore changes

| Tab | What to look for |
| --- | --- |
| Files | Search by path, filter by status, type or size, then click **Apply**. Double-click a folder to explore it. |
| Space map | Explore the 50 largest files or groups in the later snapshot. Click a file to select it in Explorer. |
| Analytics | Compare disk usage. Click a folder, chart segment, legend entry or status row to see the matching files. |

**Disk usage** covers the entire volume, even for a folder scan. Growth charts count new files and size increases before subtracting deletions or shrinkage. They cover the full comparison. Each folder counts its direct files only. Categories are estimates based on paths and extensions.

**Read errors** and **Skipped links** open separate lists. DiskDiff skips links to avoid scanning the same folders twice. Click a recorded link target to open it in Explorer. Access differences can affect totals. Where the scan log identifies an inaccessible path, DiskDiff flags unavailable entries separately.

## Export and privacy

Open **Export** to save or copy Markdown or JSON. **No limit** (default) includes all results in the current **Files** filter and sort order. Choose a numeric limit for a shorter report. The preview shows up to 200 entries. JSON uses `"limit": null` for unlimited exports.

- **Show full paths** keeps the original paths.
- **Hide profile name** masks profile paths. File and folder names can still reveal personal data.
- **Hide all names** replaces path components with numbers.

Check the preview before sharing. Snapshot files (`.ddsnap`) contain original paths, timestamps and identifiers, without file contents. Keep them private and open only trusted snapshots.

## Licenses

DiskDiff uses the [MIT License](LICENSE). The [Press Start 2P](assets/PressStart2P-OFL.txt) font uses the SIL Open Font License 1.1. Click the DiskDiff title in the app to view the font license.
