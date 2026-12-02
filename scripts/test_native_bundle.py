import hashlib
import json
from pathlib import Path
import tempfile
import unittest
import zipfile

from package_native import refresh_mac_update


class MacUpdateBundleTests(unittest.TestCase):
    def test_signed_files_symlinks_and_feed_are_updated_together(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            app = root / 'BenchUpAI.app'
            mac = app / 'Contents/MacOS'
            resources = app / 'Contents/Resources'
            mac.mkdir(parents=True)
            resources.mkdir()
            (mac / 'benchup-app').write_bytes(b'signed executable')
            (mac / 'UpdateMac').write_bytes(b'signed updater')
            (resources / 'sq.version').write_text('version metadata')
            (mac / 'sq.version').symlink_to('../Resources/sq.version')
            archive = root / 'full.nupkg'
            with zipfile.ZipFile(archive, 'w') as z:
                z.writestr('app.nuspec', 'original manifest')
                z.writestr('lib/app/Contents/MacOS/stale-license', 'old')
            feed = root / 'releases.osx-arm64.json'
            feed.write_text(json.dumps({'Assets': [{'Type': 'Full', 'FileName': archive.name}]}))
            refresh_mac_update(root, app)
            with zipfile.ZipFile(archive) as z:
                self.assertEqual(z.read('app.nuspec'), b'original manifest')
                self.assertEqual(z.read('lib/app/Contents/MacOS/benchup-app'), b'signed executable')
                self.assertEqual(z.read('lib/app/Contents/MacOS/UpdateMac'), b'signed updater')
                self.assertEqual(z.read('lib/app/Contents/MacOS/sq.version.__symlink'), b'../Resources/sq.version')
                self.assertNotIn('lib/app/Contents/MacOS/stale-license', z.namelist())
            asset = json.loads(feed.read_text())['Assets'][0]
            self.assertEqual(asset['Size'], archive.stat().st_size)
            self.assertEqual(asset['SHA256'], hashlib.sha256(archive.read_bytes()).hexdigest().upper())
            self.assertEqual(asset['SHA1'], hashlib.sha1(archive.read_bytes()).hexdigest().upper())
