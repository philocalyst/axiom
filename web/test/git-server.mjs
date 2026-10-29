import { execFileSync, spawnSync } from 'node:child_process';
import { mkdtemp, mkdir, writeFile, rm } from 'node:fs/promises';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

export async function localRemote(source, credentials) {
  const root = await mkdtemp(join(process.env.AXIOM_TEST_TMPDIR || tmpdir(), 'axiom-git-'));
  const bare = join(root, 'book.git');
  const author = join(root, 'author');
  const env = {
    ...process.env,
    GIT_CONFIG_NOSYSTEM: '1',
    GIT_CONFIG_GLOBAL: '/dev/null',
    GIT_TERMINAL_PROMPT: '0',
  };
  const git = (cwd, ...args) =>
    execFileSync('git', ['-C', cwd, ...args], {
      env,
      encoding: 'utf8',
      stdio: ['ignore', 'pipe', 'pipe'],
    }).trim();
  git(root, 'init', '--bare', '--initial-branch=main', bare);
  git(bare, 'config', 'http.receivepack', 'true');
  git(root, 'init', '--initial-branch=main', author);
  git(author, 'config', 'user.name', 'Browser Git Test');
  git(author, 'config', 'user.email', 'browser@example.invalid');
  await mkdir(join(author, 'nested'));
  await writeFile(join(author, 'axiom.ax'), source);
  await writeFile(join(author, 'nested/notes.ax'), '// A second authored source.\n');
  await writeFile(join(author, 'README.md'), 'Keep non-ledger repository files.\n');
  git(author, 'add', '.');
  git(author, 'commit', '-m', 'Initial fixture');
  git(author, 'remote', 'add', 'origin', bare);
  git(author, 'push', '-u', 'origin', 'main');
  const requests = [];
  const server = createServer(async (request, response) => {
    response.setHeader('Access-Control-Allow-Origin', '*');
    response.setHeader('Access-Control-Allow-Headers', 'content-type, authorization, git-protocol');
    response.setHeader('Access-Control-Allow-Methods', 'GET, POST, OPTIONS');
    if (request.method === 'OPTIONS') return response.writeHead(204).end();
    const url = new URL(request.url, 'http://127.0.0.1');
    if (!url.pathname.startsWith('/book.git/')) return response.writeHead(404).end();
    const record = { method: request.method, path: url.pathname, query: url.search };
    requests.push(record);
    if (credentials) {
      record.authenticated =
        request.headers.authorization ===
        `Basic ${Buffer.from(`${credentials.username}:${credentials.token}`).toString('base64')}`;
      if (!record.authenticated) {
        record.status = 401;
        return response
          .writeHead(401, { 'WWW-Authenticate': 'Basic realm="Axiom test repository"' })
          .end();
      }
    }
    try {
      const chunks = [];
      for await (const chunk of request) chunks.push(chunk);
      const input = Buffer.concat(chunks);
      const result = spawnSync('git', ['http-backend'], {
        env: {
          ...env,
          GIT_PROJECT_ROOT: root,
          GIT_HTTP_EXPORT_ALL: '1',
          PATH_INFO: url.pathname,
          QUERY_STRING: url.search.slice(1),
          REQUEST_METHOD: request.method,
          CONTENT_TYPE: request.headers['content-type'] || '',
          CONTENT_LENGTH: String(input.length),
          HTTP_GIT_PROTOCOL: request.headers['git-protocol'] || '',
          REMOTE_ADDR: '127.0.0.1',
        },
        input,
        maxBuffer: 64 * 1024 * 1024,
      });
      if (result.error || result.status !== 0)
        throw result.error || new Error(result.stderr.toString());
      const split = result.stdout.indexOf('\r\n\r\n');
      if (split < 0) throw new Error('Git backend returned no CGI headers.');
      let status = 200;
      for (const line of result.stdout.subarray(0, split).toString().split('\r\n')) {
        const at = line.indexOf(':');
        const name = line.slice(0, at);
        const value = line.slice(at + 1).trim();
        if (name.toLowerCase() === 'status') status = Number(value.split(' ')[0]);
        else response.setHeader(name, value);
      }
      record.status = status;
      response.writeHead(status).end(result.stdout.subarray(split + 4));
    } catch (error) {
      record.error = String(error);
      response.writeHead(500).end(String(error));
    }
  });
  try {
    await new Promise((resolve, reject) => {
      server.once('error', reject);
      server.listen(0, '127.0.0.1', resolve);
    });
  } catch (error) {
    await rm(root, { recursive: true, force: true });
    throw error;
  }
  return {
    directory: root,
    url: `http://127.0.0.1:${server.address().port}/book.git`,
    requests,
    head: () => git(bare, 'rev-parse', 'main'),
    text: (path = 'axiom.ax') =>
      execFileSync('git', ['-C', bare, 'show', `main:${path}`], { env, encoding: 'utf8' }),
    async advance(text) {
      git(author, 'fetch', 'origin');
      git(author, 'reset', '--hard', 'origin/main');
      await writeFile(join(author, 'axiom.ax'), text);
      git(author, 'add', 'axiom.ax');
      git(author, 'commit', '-m', 'Remote advance');
      git(author, 'push', 'origin', 'main');
      return this.head();
    },
    async close() {
      await new Promise((resolve) => server.close(resolve));
      await rm(root, { recursive: true, force: true });
    },
  };
}
