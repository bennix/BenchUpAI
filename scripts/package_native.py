"""Produce native DEB/RPM/DMG installers in CI from an existing executable."""
import argparse
import os
from pathlib import Path
import plistlib
import xml.etree.ElementTree as ET
import shutil
import subprocess
import tempfile


def run(*args):
    subprocess.run(args, check=True)


def package(platform, version):
    output = Path('dist').resolve()
    output.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        if platform == 'linux-x64':
            (root / 'usr/bin').mkdir(parents=True)
            shutil.copy2('package/benchup-app', root / 'usr/bin/benchup-ai')
            desktop = root / 'usr/share/applications'
            desktop.mkdir(parents=True)
            (desktop / 'benchup-ai.desktop').write_text('[Desktop Entry]\nType=Application\nName=BenchUpAI\nExec=benchup-ai\nIcon=benchup-ai\nCategories=Graphics;3DGraphics;\nTerminal=false\n')
            icons = root / 'usr/share/icons/hicolor/256x256/apps'
            icons.mkdir(parents=True)
            shutil.copy2('assets/branding/icon-256.png', icons / 'benchup-ai.png')
            for kind in ['deb', 'rpm']:
                run('fpm', '-s', 'dir', '-t', kind, '-n', 'benchup-ai', '-v', version,
                    '--architecture', 'amd64' if kind == 'deb' else 'x86_64',
                    '--maintainer', 'BenchUpAI contributors', '--license', 'MIT',
                    '--url', 'https://github.com/bennix/BenchUpAI',
                    '--description', 'AI-assisted 3D modeling and scene editing',
                    '--package', str(output / f'BenchUpAI-{version}-linux-x64.{kind}'), '-C', str(root), 'usr')
        elif platform == 'macos-arm64':
            identity = os.environ.get('MACOS_SIGN_APP_IDENTITY')
            profile = os.environ.get('BENCHUP_MACOS_NOTARY_PROFILE')
            if os.environ.get('BENCHUP_REQUIRE_DMG_NOTARIZATION') == '1' and not (identity and profile):
                raise RuntimeError('DMG release requires signing and notarization credentials')
            # Keep Velopack's manifest and helper so a DMG-installed app can
            # check, download and apply releases through the in-app updater.
            archives = list(output.glob('*osx-arm64-Portable.zip'))
            if len(archives) != 1:
                raise RuntimeError('Expected one macOS portable bundle with updater support')
            run('ditto', '-x', '-k', str(archives[0]), str(root))
            apps = list(root.glob('*.app'))
            if len(apps) != 1:
                raise RuntimeError('Portable archive must contain one application')
            app = root / 'BenchUpAI.app'
            if apps[0] != app:
                apps[0].rename(app)
            contents = app / 'Contents'
            manifest = contents / 'MacOS/sq.version'
            metadata = ET.parse(manifest).getroot().find('{*}metadata')
            if metadata is None or metadata.findtext('{*}version') != version:
                raise RuntimeError('Updater manifest version must match the DMG version')
            executable = contents / 'MacOS' / metadata.findtext('{*}mainExe', '')
            helper = contents / 'MacOS/UpdateMac'
            if not executable.is_file() or not helper.is_file():
                raise RuntimeError('Application executable and update helper are required')
            plist = contents / 'Info.plist'
            info = plistlib.loads(plist.read_bytes())
            info['CFBundleDisplayName'] = 'BenchUpAI'
            plist.write_bytes(plistlib.dumps(info))
            if identity:
                for binary in [executable, helper]:
                    run('codesign', '--force', '--options', 'runtime', '--timestamp', '--sign', identity, str(binary))
                run('codesign', '--force', '--options', 'runtime', '--timestamp', '--sign', identity, str(app))
                run('codesign', '--verify', '--deep', '--strict', str(app))
            os.symlink('/Applications', root / 'Applications')
            dmg = output / f'BenchUpAI-{version}-macos-arm64.dmg'
            run('hdiutil', 'create', '-volname', 'BenchUpAI', '-srcfolder', str(root), '-ov', '-format', 'UDZO', str(dmg))
            if identity and profile:
                run('codesign', '--sign', identity, '--timestamp', str(dmg))
                run('xcrun', 'notarytool', 'submit', str(dmg), '--keychain-profile', profile,
                    '--keychain', os.environ['BENCHUP_MACOS_KEYCHAIN'], '--wait', '--timeout', '20m')
                run('xcrun', 'stapler', 'staple', str(dmg))
                run('xcrun', 'stapler', 'validate', str(dmg))


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--platform', required=True)
    parser.add_argument('--version', required=True)
    args = parser.parse_args()
    package(args.platform, args.version)
