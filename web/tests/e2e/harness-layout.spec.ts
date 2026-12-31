import { expect, test as base } from '@playwright/test'
import { chmod, link, lstat, mkdir, mkdtemp, readFile, readdir, realpath, rm, symlink, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { prepareHarnessRoot } from './harness.ts'

const suffix = process.platform === 'win32' ? '.exe' : ''
const share = 'usr/share/sousarc'
const artifacts = [
  'usr/bin/sousarc-authority-server' + suffix,
  'usr/bin/sousarc-content-server' + suffix,
  share + '/info/build-info-authority.json',
  share + '/info/build-info-content.json',
  share + '/info/build-info-web.json',
  share + '/info/manifest-authority.json',
  share + '/info/manifest-authority.json.sig',
  share + '/info/manifest-content.json',
  share + '/info/manifest-content.json.sig',
  share + '/frontend/index.html',
  share + '/frontend/assets/main.js',
  share + '/frontend/assets/main.wasm',
  share + '/keys/public/signature.pem',
  share + '/keys/authority/public/as_product.pem',
  share + '/keys/authority/public/as_product.pem.sig',
  share + '/keys/content/public/cs_product.pem',
  share + '/keys/content/public/cs_product.pem.sig',
]
const excluded = [
  'usr/bin/other',
  share + '/keys/private/signature-priv.pem',
  share + '/keys/authority/private/as_product-priv.pem',
  share + '/keys/content/private/cs_product-priv.pem',
  share + '/dictionaries/existing/metadata.json',
  'etc/sousarc/authority/authority-server.toml',
  'etc/sousarc/content/content-server.toml',
  'var/lib/sousarc/authority/db/existing',
  'var/lib/sousarc/content/db/existing',
  'var/lib/sousarc/authority/images/existing',
]

const test = base.extend<{ deployment: { source: string; root: string } }>({
  deployment: async ({}, use) => {
    // Synthetic files exercise the copy rules without a real deployment or DB.
    const dir = await mkdtemp(join(await realpath(tmpdir()), 'sousarc-layout-test-'))
    try {
      const source = join(dir, 'source')
      const root = join(dir, 'root')
      for (const path of [...artifacts, ...excluded]) {
        const file = join(source, path)
        await mkdir(dirname(file), { recursive: true })
        await writeFile(file, path, { mode: 0o644 })
        // Creation mode is masked by the runner's umask. Give the synthetic
        // source all three execute bits before checking that copying keeps them.
        if (process.platform !== 'win32' && path.startsWith('usr/bin/')) await chmod(file, 0o755)
      }
      await mkdir(root)
      await use({ source, root })
    } finally {
      await rm(dir, { recursive: true, force: true })
    }
  },
})

test('copies only public artifacts into a fresh deployment root with independent files', async ({ deployment: { source, root } }) => {
  await prepareHarnessRoot(source, root)
  for (const path of artifacts) {
    const file = join(root, path)
    expect(await readFile(file, 'utf8')).toBe(path)
    const meta = await lstat(file)
    expect(meta.isFile()).toBe(true)
    expect(meta.nlink).toBe(1)
    if (process.platform !== 'win32' && path.startsWith('usr/bin/'))
      expect(meta.mode & 0o111).toBe(0o111)
  }
  for (const path of excluded)
    await expect(lstat(join(root, path))).rejects.toMatchObject({ code: 'ENOENT' })

  for (const role of ['authority', 'content']) {
    for (const path of [
      'etc/sousarc/' + role + '/tls',
      'var/lib/sousarc/' + role + '/db',
      'var/lib/sousarc/' + role + '/log-state/maintenance',
      'var/lib/sousarc/' + role + '/connect-keys/private',
      'var/lib/sousarc/' + role + '/connect-keys/public',
      'var/log/sousarc/' + role,
      'var/cache/sousarc/' + role,
    ]) {
      expect(await readdir(join(root, path))).toEqual([])
    }
  }
  expect(await readdir(join(root, 'var/lib/sousarc/authority/images'))).toEqual([])
  for (const dir of ['log-keys', 'log-admin']) {
    const authorityDir = join(root, 'var/lib/sousarc/authority', dir)
    expect(await readdir(dir === 'log-keys' ? authorityDir : join(authorityDir, 'used'))).toEqual([])
    if (process.platform !== 'win32') expect((await lstat(authorityDir)).mode & 0o777).toBe(0o700)
    await expect(lstat(join(root, 'var/lib/sousarc/content', dir))).rejects.toMatchObject({ code: 'ENOENT' })
  }
  expect(await readdir(join(root, share, 'dictionaries'))).toEqual([])
  const binary = artifacts[0]
  await writeFile(join(root, binary), 'changed')
  expect(await readFile(join(source, binary), 'utf8')).toBe(binary)
})

test('rejects symlinks in the signed frontend tree', async ({ deployment: { source, root } }) => {
  test.skip(process.platform === 'win32', 'Creating symlinks may require elevated privileges.')
  const asset = join(source, share, 'frontend/assets/main.js')
  await symlink(asset, join(dirname(asset), 'linked.js'))
  await expect(prepareHarnessRoot(source, root)).rejects.toThrow('リンク')
})

test('rejects linked ancestor directories of deployed artifacts', async ({ deployment: { source, root } }) => {
  test.skip(process.platform === 'win32', 'Creating symlinks may require elevated privileges.')
  const keys = join(source, share, 'keys/authority')
  await rm(join(keys, 'public'), { recursive: true })
  // Replace the expected directory with a symlink to the content public keys.
  await symlink(join(source, share, 'keys/content/public'), join(keys, 'public'), 'dir')
  // Provide the expected names on the target to avoid a mere missing-file error.
  await writeFile(join(keys, 'public/as_product.pem'), 'linked')
  await expect(prepareHarnessRoot(source, root)).rejects.toThrow('シンボリックリンク')
})

test('rejects hardlinked deployed executables', async ({ deployment: { source, root } }) => {
  await link(join(source, artifacts[0]), join(source, 'linked-server'))
  await expect(prepareHarnessRoot(source, root)).rejects.toThrow('リンク')
})

test('copies test dictionaries with identical directory names into separate role paths', async ({ deployment: { source, root } }) => {
  const authority = join(source, 'dictionary-a/ipadic')
  const content = join(source, 'dictionary-b/ipadic')
  for (const path of [authority, content]) {
    await mkdir(path, { recursive: true })
    await writeFile(join(path, 'metadata.json'), path)
  }
  const settings = await prepareHarnessRoot(source, root, { authority, content })
  expect(settings.authorityDictionary).toBe('search_dictionary="authority-ipadic"')
  expect(settings.contentDictionary).toBe('search_dictionary="content-ipadic"')
  expect(await readFile(join(root, share, 'dictionaries/authority-ipadic/metadata.json'), 'utf8')).toBe(authority)
  expect(await readFile(join(root, share, 'dictionaries/content-ipadic/metadata.json'), 'utf8')).toBe(content)
})
