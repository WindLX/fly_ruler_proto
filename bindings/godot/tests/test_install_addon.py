"""检查扩展安装前的协议版本门禁，不依赖 Godot 或构建工具。"""

import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path


class InstallAddonTest(unittest.TestCase):
    def test_version_mismatch_leaves_installed_addon_intact(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            script = root / "bindings/godot/scripts/install_addon.sh"
            script.parent.mkdir(parents=True)
            shutil.copyfile(Path(__file__).parents[1] / "scripts" / script.name, script)
            (root / "Cargo.toml").write_text('[workspace.package]\nversion = "1.2.3"\n')
            core = root / "core/src/lib.rs"
            core.parent.mkdir(parents=True)
            core.write_text('pub const PROTOCOL_VERSION: &str = "1.2.4";\n')
            project = root / "project"
            manifest = project / "addons/fly_ruler_proto/manifest.json"
            manifest.parent.mkdir(parents=True)
            manifest.write_text('{"version":"1.2.2"}')

            result = subprocess.run(
                ["bash", script, project], capture_output=True, text=True, check=False
            )
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("versions differ", result.stderr)
            self.assertEqual(manifest.read_text(), '{"version":"1.2.2"}')
