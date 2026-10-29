import git from 'isomorphic-git';
import http from 'isomorphic-git/http/web';
import LightningFS from '@isomorphic-git/lightning-fs';
import { Buffer } from 'buffer/';
globalThis.Buffer ??= Buffer;
const fs = new LightningFS('axiom-folio');
const dir = '/book';
let transport = { http };
let credentials = { username: 'git', password: '' };
export function configure({ proxy, username, token }) {
  if (username) credentials.username = username;
  if (token) credentials.password = token;
  transport = {
    http,
    ...(proxy ? { corsProxy: proxy } : {}),
    onAuth: () => credentials,
  };
}
export async function clone({ url, proxy, username, token }) {
  try {
    await fs.promises.stat(dir);
    throw new Error(
      'A browser repository already exists. Reload it or clear this site’s storage before cloning another.',
    );
  } catch (error) {
    if (error.code !== 'ENOENT') throw error;
  }
  await fs.promises.mkdir(dir);
  credentials = { username: 'git', password: '' };
  configure({ proxy, username, token });
  try {
    await git.clone({ fs, dir, url, ...transport, singleBranch: true, depth: 1 });
  } catch (error) {
    await removeTree(dir);
    throw error;
  }
  return readSources();
}
async function removeTree(path) {
  for (const name of await fs.promises.readdir(path)) {
    const next = `${path}/${name}`;
    const stat = await fs.promises.stat(next);
    if (stat.isDirectory()) await removeTree(next);
    else await fs.promises.unlink(next);
  }
  await fs.promises.rmdir(path);
}
export async function readSources(path = dir, prefix = '') {
  const sources = [];
  const names = await fs.promises.readdir(path).catch((error) => {
    if (path === dir && error.code === 'ENOENT')
      throw new Error('No browser repository is saved yet. Clone one first.');
    throw error;
  });
  for (const name of names) {
    if (name === '.git') continue;
    const next = `${path}/${name}`;
    const relative = `${prefix}${name}`;
    const stat = await fs.promises.stat(next);
    if (stat.isDirectory()) sources.push(...(await readSources(next, `${relative}/`)));
    else if (name.endsWith('.ax'))
      sources.push({
        path: relative,
        text: await fs.promises.readFile(next, { encoding: 'utf8' }),
      });
  }
  return sources;
}
export async function writeSources(sources) {
  for (const source of sources) {
    if (source.path.split('/').some((p) => p === '..' || p === '.' || !p))
      throw new Error('Invalid source path');
    const parts = source.path.split('/');
    let path = dir;
    for (const part of parts.slice(0, -1)) {
      path += `/${part}`;
      try {
        await fs.promises.mkdir(path);
      } catch (error) {
        if (error.code !== 'EEXIST') throw error;
      }
    }
    await fs.promises.writeFile(`${dir}/${source.path}`, source.text, { encoding: 'utf8' });
  }
}
export async function state() {
  const rows = await git.statusMatrix({ fs, dir });
  return rows
    .filter(([, head, worktree, stage]) => head !== worktree || worktree !== stage)
    .map(([path]) => path);
}
export async function commit(sources, author) {
  if (!author.name || !author.email) throw new Error('Name and email are required for a commit.');
  await writeSources(sources);
  for (const file of await state()) await git.add({ fs, dir, filepath: file });
  return git.commit({ fs, dir, message: 'Update Axiom book', author });
}
export async function pull() {
  if ((await state()).length) throw new Error('Commit local edits before fetching.');
  await git.fetch({ fs, dir, ...transport });
  const ref = await git.currentBranch({ fs, dir });
  await git.fastForward({ fs, dir, ref, ...transport });
  return readSources();
}
export async function push() {
  if ((await state()).length) throw new Error('Commit local edits before pushing.');
  return git.push({ fs, dir, ...transport });
}
