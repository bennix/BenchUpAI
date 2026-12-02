"""Produce native DEB/RPM/DMG installers in CI from an existing executable."""
import argparse
import os
from pathlib import Path
import plistlib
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
                    '--maintainer', 'BenchUpAI <zpxu@fudan.edu.cn>', '--license', 'MIT',
                    '--url', 'https://github.com/bennix/BenchUpAI',
                    '--description', 'AI-assisted 3D modeling and scene editing',
                    '--package', str(output / f'BenchUpAI-{version}-linux-x64.{kind}'), '-C', str(root), 'usr')
        elif platform == 'macos-arm64':
            app = root / 'BenchUpAI.app'
            contents = app / 'Contents'
            (contents / 'MacOS').mkdir(parents=True)
            (contents / 'Resources').mkdir()
            shutil.copy2('package/benchup-app', contents / 'MacOS/BenchUpAI')
            shutil.copy2('assets/branding/benchup.icns', contents / 'Resources/benchup.icns')
            (contents / 'Info.plist').write_bytes(plistlib.dumps({
                'CFBundleExecutable': 'BenchUpAI', 'CFBundleIdentifier': 'io.github.BenchUp3D.BenchUp',
                'CFBundleName': 'BenchUpAI', 'CFBundlePackageType': 'APPL',
                'CFBundleShortVersionString': version, 'CFBundleVersion': version,
                'CFBundleIconFile': 'benchup.icns', 'LSMinimumSystemVersion': '11.0',
                'NSHighResolutionCapable': True}))
            identity = os.environ.get('MACOS_SIGN_APP_IDENTITY')
            if identity:
                run('codesign', '--force', '--options', 'runtime', '--timestamp', '--sign', identity, str(app))
            os.symlink('/Applications', root / 'Applications')
            dmg = output / f'BenchUpAI-{version}-macos-arm64.dmg'
            run('hdiutil', 'create', '-volname', 'BenchUpAI', '-srcfolder', str(root), '-ov', '-format', 'UDZO', str(dmg))
            profile = os.environ.get('BENCHUP_MACOS_NOTARY_PROFILE')
            if identity and profile:
                run('codesign', '--sign', identity, '--timestamp', str(dmg))
                run('xcrun', 'notarytool', 'submit', str(dmg), '--keychain-profile', profile,
                    '--keychain', os.environ['BENCHUP_MACOS_KEYCHAIN'], '--wait', '--timeout', '20m')
                run('xcrun', 'stapler', 'staple', str(dmg))


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--platform', required=True)
    parser.add_argument('--version', required=True)
    args = parser.parse_args()
    package(args.platform, args.version)
