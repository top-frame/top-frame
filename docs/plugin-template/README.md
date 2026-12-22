# Plugin template

The smallest correct Top Frame plugin. Copy it, then change `plugin.json` and `run.sh`.

```bash
cp -r docs/plugin-template ~/my-plugin                 # the folder name must equal the "id"
cd ~/my-plugin
/path/to/top-frame/scripts/plugin-lint.sh .            # ends with: OK my-plugin
topframe plugin install . && topframe plugin enable my-plugin
```

The fields, the output format and the sandbox rules are in
[PLUGIN-AUTHORING.md](../PLUGIN-AUTHORING.md).

Three things to remember: print at most 24 characters on the first line, say so when a value cannot be
read, and never print a secret.
