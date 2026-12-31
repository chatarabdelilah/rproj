"""Live, disposable acceptance for the matching built worker (Windows, Python 3.11+)."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile
import tomllib


def run(cwd, env, *args, check=True):
    result = subprocess.run(args, cwd=cwd, env=env, stdin=subprocess.DEVNULL,
                            capture_output=True, text=True, encoding='utf-8',
                            errors='replace', timeout=300)
    if check and result.returncode:
        raise RuntimeError(f'{args[0]} exited {result.returncode}: {result.stderr[-1500:]}')
    return result


def prove(root, binary, target):
    project = root / 'Test démo'
    project.mkdir()
    env = {**os.environ}
    if target == 'rokit':
        env['ROKIT_ROOT'] = str(root / 'rokit-storage')
        Path(env['ROKIT_ROOT']).mkdir()
        run(root, env, 'rokit', '--version')
        run(project, env, 'rokit', 'trust', 'rojo-rbx/rojo')
        record = project / 'rokit.toml'
        record.write_text('# preserve comment\n[tools]\neditor = "rojo-rbx/rojo@7.6.1"\n')
    else:
        record = project / 'wally.toml'
        record.write_text('[package]\nname = "proof/live"\nversion = "0.1.0"\nrealm = "shared"\n'
                          'registry = "https://github.com/UpliftGames/wally-index"\n'
                          '[dependencies]\nSignals = "sleitnick/signal@=1.5.0"\n')
        (project / 'default.project.json').write_text(json.dumps({'name': 'Live', 'tree': {
            '$className': 'DataModel', 'ReplicatedStorage': {'packages': {'$path': 'Packages'}}}}))
        run(project, env, 'wally', 'install')
        run(project, env, 'rojo', 'sourcemap', 'default.project.json', '--output', 'sourcemap.json')
        run(project, env, 'wally-package-types', '-s', 'sourcemap.json', 'Packages')

    observed = json.loads(run(project, env, binary, 'updates', '--json').stdout)
    entry = next(e for e in observed['entries'] if e['local']['alias'] in ('editor', 'Signals'))
    version = entry['comparison']['latest_stable']
    if not entry['observed'] or not version:
        raise RuntimeError('Public release observation unavailable')
    selection = {'project': observed['project'], 'local': entry['local'], 'version': version}

    def job(action, expect_success=True):
        with tempfile.TemporaryDirectory(dir=root) as path:
            ipc = Path(path)
            req = {'id': ipc.name, 'protocol': 3, 'action': action}
            (ipc / 'request.json').write_text(json.dumps(req),encoding='utf-8')
            result = run(project, env, binary, '--rproj-workbench', 'reviewed-update-job', path, check=False)
            try:
                report = json.loads((ipc / 'report.json').read_text(encoding='utf-8'))
            except (OSError, ValueError) as exc:
                raise RuntimeError(f'Invalid worker report (exit {result.returncode}): {result.stderr[-1500:]}') from exc
            if report['id'] != ipc.name or (result.returncode == 0) != expect_success:
                raise RuntimeError(f'Unexpected worker outcome: {report["state"]}')
            return report['state']

    if target == 'manage':
        config = project / 'rproj.toml'
        config.write_text('mode = "expert"\npackage_workflow = "wally"\npackages = [] # keep\n')
        lock = project / 'wally.lock'

        def request(intent, pin=None):
            report = json.loads(run(project, env, binary, 'updates', '--json').stdout)
            local = next(e['local'] for e in report['entries'] if e['local']['alias'] == 'Signals')
            return {'intent': intent, 'project': report['project'], 'local': local,
                    'version': pin or local['locked']}

        def apply(change, required):
            proposal = job({'Prepare': change})['Prepared']
            if proposal['blockers'] or not any(required in c for c in proposal['changes']):
                raise RuntimeError(f'Unexpected review: {proposal}')
            if job({'Apply': proposal}) != 'Applied':
                raise RuntimeError('Confirmed package operation failed')
            print(f'Verified {change["intent"]} at {change["version"]}', flush=True)

        recovery = project / '.rproj-update-interrupted'
        recovery.mkdir()
        refusal = job({'Prepare': request('Remove')}, False)['Failed']
        if refusal['possible_writes'] or 'incomplete' not in refusal['reason']:
            raise RuntimeError(f'Expected interrupted operation refusal: {refusal}')
        recovery.rmdir()
        remove = request('Remove')
        search_path = env['PATH']
        try:
            env['PATH'] = str(root)
            refusal = job({'Prepare': remove}, False)['Failed']
            if refusal['possible_writes'] or 'Missing wally' not in refusal['reason']:
                raise RuntimeError(f'Expected missing Wally refusal: {refusal}')
        finally:
            env['PATH'] = search_path
        apply(request('Pin', version), f'@={version}')
        apply(request('Pin', '1.5.0'), 'Downgrade')
        if tomllib.loads(record.read_text())['dependencies']['Signals'] != 'sleitnick/signal@=1.5.0':
            raise RuntimeError('Incorrect pin after downgrade')
        alias = next((project / 'Packages').glob('Signals.lu*'))
        contents = alias.read_bytes()
        before = (lock.read_bytes(), record.read_bytes(), config.read_bytes())
        alias.unlink()
        restore = request('Restore')
        lock.unlink()
        if job({'Prepare': restore}, False)['Failed']['possible_writes'] or alias.exists():
            raise RuntimeError('Missing lock was accepted')
        lock.write_bytes(before[0])
        extra = project / 'Packages' / 'local.luau'
        extra.write_text('-- keep')
        blocked = job({'Prepare': restore})['Prepared']
        if not any('local.luau' in line for line in blocked['blockers']):
            raise RuntimeError('Local file did not block restore')
        extra.unlink()
        apply(restore, 'Restore')
        if alias.read_bytes() != contents or (lock.read_bytes(), record.read_bytes(), config.read_bytes()) != before:
            raise RuntimeError('Restoration changed declarations, lock, or generated content')
        apply(request('Remove'), 'Remove [dependencies]')
        if alias.exists() or tomllib.loads(record.read_text())['dependencies'] or not alias.parent.is_dir():
            raise RuntimeError('Last alias removal did not preserve the empty mount')
        run(project, env, 'rojo', 'sourcemap', 'default.project.json')
        return

    if target in ('install', 'first', 'server', 'dev'):
        if target == 'first':
            project = root / 'Empty project'
            project.mkdir()
            record = project / 'wally.toml'
            record.write_text('[package]\nname = "proof/empty"\nversion = "0.1.0"\nrealm = "shared"\n'
                              'registry = "https://github.com/UpliftGames/wally-index"\n[dependencies]\n')
            (project / 'default.project.json').write_text(json.dumps({'name': 'Empty', 'tree': {
                '$className': 'DataModel', 'ReplicatedStorage': {'packages': {'$path': 'Packages'}}}}))
            observed = json.loads(run(project, env, binary, 'updates', '--json').stdout)
        config = project / 'rproj.toml'
        config.write_text('mode = "expert"\npackage_workflow = "wally"\npackages = [] # saved\n')
        inactive = project / 'jest.project.json'
        inactive.write_bytes(b'{"tree":{}}\n')
        addition = {'intent': 'Install', 'project': observed['project'], 'version': '0.11.0',
                    'local': {**entry['local'], 'package': 'littensy/charm', 'alias': 'Async',
                              'requirement': '=0.11.0', 'locked': None, 'declaration': '',
                              'presence': 'missing', 'resolution': 'unlocked'}}
        section, directory = 'dependencies', 'Packages'
        if target == 'install':
            lock = project / 'wally.lock'
            original_lock = lock.read_bytes()
            lock.write_bytes(b'')
            refusal = job({'Prepare': addition}, False)['Failed']
            if refusal['possible_writes'] or 'wally.lock' not in refusal['reason']:
                raise RuntimeError(f'Expected invalid lock refusal: {refusal}')
            lock.write_bytes(original_lock)
            saved = config.read_bytes()
            config.write_text('mode = "expert"\npackage_workflow = "wally"\n'
                              'packages = ["jest", "jest-globals"]\n[capabilities]\ntest = "jest-roblox"\n')
            inactive.write_bytes(b'{"name":"Invalid","tree":{"$className":123}}\n')
            refusal = job({'Prepare': addition}, False)['Failed']
            if refusal['possible_writes'] or 'Rojo could not validate jest.project.json' not in refusal['reason']:
                raise RuntimeError(f'Expected invalid Jest project refusal: {refusal}')
            config.write_bytes(saved)
            inactive.write_bytes(b'{"tree":{}}\n')
        if target in ('server', 'dev'):
            section = f'{target}-dependencies'
            directory = 'ServerPackages' if target == 'server' else 'DevPackages'
            addition['local']['realm'] = section
        if target == 'dev':
            refusal = job({'Prepare': addition}, False)['Failed']
            if refusal['possible_writes'] or 'DevPackages' not in refusal['reason']:
                raise RuntimeError(f'Expected missing dev mount refusal: {refusal}')
            rojo = project / 'default.project.json'
            tree = json.loads(rojo.read_text())
            tree['tree']['ReplicatedStorage']['devPackages'] = {'$path': directory}
            rojo.write_text(json.dumps(tree))
            (project / directory).mkdir()
            run(project, env, 'rojo', 'sourcemap', rojo.name, '--output', 'sourcemap.json')
        plan = job({'Prepare': addition})['Prepared']
        if plan['blockers'] or 'Async' in record.read_text():
            raise RuntimeError(f'Unexpected installation review: {plan}')
        config.write_text(config.read_text() + '# concurrent save\n')
        def snapshot():
            return {p.relative_to(project): p.read_bytes() if p.is_file() else None
                    for p in project.rglob('*')}

        before = snapshot()
        refusal = job({'Apply': plan}, False)['Failed']
        if (refusal['possible_writes'] or 'Inputs or resolution changed' not in refusal['reason']
                or snapshot() != before):
            raise RuntimeError('Stale project configuration was accepted')
        plan = job({'Prepare': addition})['Prepared']
        if job({'Apply': plan}) != 'Applied':
            raise RuntimeError('Package installation did not finish')
        manifest = tomllib.loads(record.read_text())
        declarations = manifest[section]
        expected = {'Async': 'littensy/charm@=0.11.0'}
        if target == 'install':
            expected['Signals'] = 'sleitnick/signal@=1.5.0'
        if target != 'first' and manifest['dependencies']['Signals'] != 'sleitnick/signal@=1.5.0':
            raise RuntimeError('Another direct dependency changed')
        if (declarations != expected
                or inactive.read_bytes() != b'{"tree":{}}\n'
                or tomllib.loads(config.read_text())['packages'] != ['charm']
                or '# saved' not in config.read_text() or '# concurrent save' not in config.read_text()
                or not any(b'export type' in p.read_bytes() for p in (project / directory).glob('Async.lu*'))):
            raise RuntimeError('Unexpected install effects')
        print('Verified exact installation, custom alias, recorded choice and stale review refusal.')
        if target == 'dev':
            # Exercise the older production sourcemap with a Jest-only mount.
            saved = config.read_bytes()
            production = rojo.read_bytes()
            original_map = (project / 'sourcemap.json').read_bytes()
            inactive.write_bytes(production)
            run(project, env, 'rojo', 'sourcemap', inactive.name, '--output', 'sourcemap.json')
            expected_map = (project / 'sourcemap.json').read_bytes()
            del tree['tree']['ReplicatedStorage']['devPackages']
            rojo.write_text(json.dumps(tree))
            config.write_text('mode = "expert"\npackage_workflow = "wally"\n'
                              'packages = ["charm", "jest", "jest-globals"]\n[capabilities]\ntest = "jest-roblox"\n')
            run(project, env, 'rojo', 'sourcemap', rojo.name, '--output', 'sourcemap.json')
            sourcemap = project / 'sourcemap.json'
            legacy = sourcemap.read_bytes()
            alias = next((project / directory).glob('Async.lu*'))
            contents = alias.read_bytes()
            alias.unlink()
            report = json.loads(run(project, env, binary, 'updates', '--json').stdout)
            dependency = next(e['local'] for e in report['entries'] if e['local']['alias'] == 'Async')
            restore = {'intent': 'Restore', 'project': report['project'], 'local': dependency,
                       'version': dependency['locked']}
            sourcemap.write_bytes(legacy + b'\n')
            blocked = job({'Prepare': restore})['Prepared']
            if not any('sourcemap.json' in b for b in blocked['blockers']):
                raise RuntimeError('Modified production sourcemap was accepted')
            sourcemap.write_bytes(legacy)
            proposal = job({'Prepare': restore})['Prepared']
            if proposal['blockers'] or not any('jest.project.json' in c for c in proposal['changes']):
                raise RuntimeError(f'Unexpected Jest restore review: {proposal}')
            before = rojo.read_bytes()
            if (job({'Apply': proposal}) != 'Applied' or alias.read_bytes() != contents
                    or rojo.read_bytes() != before or sourcemap.read_bytes() != expected_map):
                raise RuntimeError('Jest restore changed production mounts or generated the wrong file')
            print('Verified restoration with an isolated development mount and legacy sourcemap.')
            sourcemap.write_bytes(original_map)
            config.write_bytes(saved)
            rojo.write_bytes(production)
            inactive.write_bytes(b'{"tree":{}}\n')
        observed = json.loads(run(project, env, binary, 'updates', '--json').stdout)
        local = next(e['local'] for e in observed['entries'] if e['local']['alias'] == 'Async')
        remove = {'intent': 'Remove', 'project': observed['project'], 'local': local,
                  'version': local['locked']}
        proposal = job({'Prepare': remove})['Prepared']
        if proposal['blockers'] or job({'Apply': proposal}) != 'Applied':
            raise RuntimeError(f'Unexpected removal review: {proposal}')
        remaining = tomllib.loads(record.read_text())
        if (tomllib.loads(config.read_text())['packages'] or 'Async' in remaining[section]
                or not (project / directory).is_dir() or any((project / directory).glob('Async.lu*'))
                or (target != 'first' and remaining['dependencies']['Signals'] != 'sleitnick/signal@=1.5.0')):
            raise RuntimeError('Removal disturbed another alias, lost a mount or left a saved choice')
        run(project, env, 'rojo', 'sourcemap', 'default.project.json', '--output', 'sourcemap.json')
        print(f'Verified {section} removal and surviving mounts.')
        return

    original = record.read_bytes()
    if target == 'wally':
        extra = project / 'Packages' / 'local.luau'
        extra.write_text('-- preserve')
        blocked = job({'Prepare': selection})['Prepared']
        if not any('local.luau' in b for b in blocked['blockers']):
            raise RuntimeError('Local file did not block Apply')
        if job({'Apply': blocked}, False)['Failed']['possible_writes'] or extra.read_text() != '-- preserve':
            raise RuntimeError('Blocked Apply disturbed the project')
        extra.unlink()
    plan = job({'Prepare': selection})['Prepared']
    if plan['blockers'] or record.read_bytes() != original:
        raise RuntimeError(f'Unexpected preparation: {plan["blockers"]}')
    record.write_bytes(original + b'# external change\n')
    refusal = job({'Apply': plan}, False)['Failed']
    if (refusal['possible_writes'] or 'changed' not in refusal['reason']
            or record.read_bytes() != original + b'# external change\n'):
        raise RuntimeError('Stale Apply reported writes')
    plan = job({'Prepare': selection})['Prepared']
    if target == 'rokit':
        cache = root / 'warm-cache'
        cache.mkdir()
        (cache / 'rokit.toml').write_text('[tools]\n')
        run(cache, env, 'rokit', 'add', f'rojo-rbx/rojo@{version}', 'editor')
        artifact = Path(env['ROKIT_ROOT']) / 'tool-storage/rojo-rbx/rojo' / version / 'rojo.exe'
        released = artifact.read_bytes()
        artifact.write_bytes(b'incorrect cached version')
        refusal = job({'Apply': plan}, False)['Failed']
        if 'Cached executable differs' not in refusal['reason'] or not refusal['possible_writes']:
            raise RuntimeError(f'Expected explicit cached artifact refusal: {refusal}')
        if tomllib.loads(record.read_text())['tools']['editor'] != 'rojo-rbx/rojo@7.6.1':
            raise RuntimeError('Corrupt cache changed the project pin')
        artifact.write_bytes(released)
        plan = job({'Prepare': selection})['Prepared']
    if job({'Apply': plan}) != 'Applied':
        raise RuntimeError('Missing confirmed success')
    key, alias = ('tools', 'editor') if target == 'rokit' else ('dependencies', 'Signals')
    expected = f'rojo-rbx/rojo@{version}' if target == 'rokit' else f'sleitnick/signal@={version}'
    if (tomllib.loads(record.read_text())[key][alias] != expected
            or b'# external change' not in record.read_bytes()):
        raise RuntimeError('Final declaration differs from review')
    print(f'{target}: stale review refused, confirmed {alias} {version} in a disposable project.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=Path)
    parser.add_argument('target', choices=['wally', 'rokit', 'install', 'first', 'server', 'dev', 'manage'])
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix='rproj-worker-proof-') as directory:
        prove(Path(directory), args.binary.resolve(strict=True), args.target)
