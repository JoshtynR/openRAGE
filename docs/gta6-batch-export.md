# GTA VI batch asset export (experimental)

This feature exports supported, locally readable GTA VI resources into separate files for use in a Unity import pipeline. It does not include game files or keys and does not guarantee that every game resource is supported.

## Build

From the repository root:

~~~powershell
cargo build --release -p openrage-cli
~~~

The executable is normally at target/release/openrage.exe on Windows.

## Prepare the local index

~~~powershell
.\target\release\openrage.exe --game "D:\YourGameFiles" index
~~~

The game directory must contain supported RPF9 archives or a recognized GTA VI executable. The repository's RPF9 readers need a usable archive table or recovery information; not all copies provide that.

## Small test

~~~powershell
.\target\release\openrage.exe --game "D:\YourGameFiles" export-assets --out "D:\LeonidaExport" --limit 10
~~~

The limit applies independently to model source files, distinct texture keys, and map files. Dictionary source files may contain multiple drawable members.

## Complete supported-asset export

~~~powershell
.\target\release\openrage.exe --game "D:\YourGameFiles" export-assets --out "D:\LeonidaExport"
~~~

By default the exporter skips nonempty output files, which makes restarting interrupted runs practical. To replace converted files:

~~~powershell
.\target\release\openrage.exe --game "D:\YourGameFiles" export-assets --out "D:\LeonidaExport" --overwrite
~~~

Use --skip-models, --skip-textures, or --skip-world to run a subset. The output directory must not be within the game directory. Exporting an entire installation can consume substantial disk space.

## Output structure

~~~text
LeonidaExport/
  models/          Separate GLB models and drawable dictionary members
  textures/        DDS textures named by 64-bit game texture key
  materials/       JSON shader hashes and sampler-to-texture references
  world/
    maps/          JSON per indexed .#map file; transforms and LOD parent info
    index.json     Placement export counts and sampled errors
  manifests/
    models.jsonl   Source path -> model hash -> GLB and material file
    textures.jsonl Texture key -> DDS; dimensions, mip counts, failures
    summary.json  Export summary
~~~

The world JSON records Rockstar coordinates and quaternion components as read. The GLB writer uses OpenRAGE's existing glTF coordinate conversion. **A Unity importer must convert world placements consistently to the same coordinate system** rather than applying the raw positions/rotations unchanged.

## Limitations and verification

- Full-size DDS uses the original texture-pool decoder. Some BC6H/BC7 BCPack encodings, volume textures and other unknown formats remain unsupported; the decoder may choose a smaller readable mip. Check the reported output resolution.
- GLB currently uses the existing OpenRAGE glTF writer and its own texture/material behavior; DDS textures are also exported separately with reference metadata. A Unity material importer is not included yet.
- Exportable models include indexed .#dr and .#ft model files and drawable members of .#dd files. This is not a complete animation, collision, audio, shader-parameter or game-logic export.
- World JSON includes per-instance model hashes, positions, rotations, scales, LOD levels and parent relationships. Unknown or unreadable map entries may be missing.
- The report counts distinguish successful output from failures; a completed command **does not imply 100% game coverage**.
- First run: verify GLBs can be opened, DDS files render, and a small number of map placements align in Unity before attempting a full export.
