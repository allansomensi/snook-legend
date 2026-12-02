// Photographs the trailer's stage (stage.html), frame by frame, into a
// video (Playwright's Chromium, ffmpeg):
//   node render.js <lang> <work dir> <out.mp4> [first frame] [last frame, not included]
//   node render.js <lang> <work dir> --stills <dir> <frame> [frame...]   (pictures of frames, to look at)
// TRAILER_FORMAT=vertical photographs the stage laid out upright (1080x1920).
// It also writes what the sound is mixed from beside the video (<out>.edl.json).
const { chromium } = require('playwright');
const { spawn } = require('child_process');
const fs = require('fs');
const path = require('path');

(async () => {
  const [lang, work, out, ...rest] = process.argv.slice(2);
  const fps = 30;
  const format = process.env.TRAILER_FORMAT === 'vertical' ? 'vertical' : 'wide';
  const [vw, vh] = format === 'vertical' ? [1080, 1920] : [1920, 1080];
  const browser = await chromium.launch({ args: ['--allow-file-access-from-files', '--font-render-hinting=none'] });
  const page = await browser.newPage({ viewport: { width: vw, height: vh } });
  page.on('pageerror', (e) => console.error('page error:', e.message));
  page.on('console', (m) => { if (m.type() === 'error') console.error('console:', m.text()); });
  await page.goto('file://' + path.join(__dirname, 'stage.html') + `?lang=${lang}&work=${path.resolve(work)}&format=${format}`);
  await page.waitForFunction(() => window.READY === true, null, { timeout: 60000 });
  // (A mask from a file:// address is refused: the wordmark goes in as data.)
  const wordmark = path.join(__dirname, '../../../crates/client/assets/wordmark.png');
  const data = 'data:image/png;base64,' + fs.readFileSync(wordmark).toString('base64');
  await page.evaluate((d) => document.documentElement.style.setProperty('--mask', `url(${d})`), data);
  await page.evaluate(async () => {
    await document.fonts.ready;
    await Promise.all([...document.fonts].map((f) => f.load().catch(() => {})));
    await Promise.all([...document.images].filter((i) => i.src).map((i) => i.decode().catch(() => {})));
  });
  if (out === '--stills') {
    const [dir, ...list] = rest;
    fs.mkdirSync(dir, { recursive: true });
    for (const f of list) {
      await page.evaluate((f) => window.render(f), Number(f));
      await page.screenshot({ path: path.join(dir, `f${String(f).padStart(4, '0')}.jpg`), type: 'jpeg', quality: 88 });
    }
    await browser.close();
    return;
  }
  const first = Number(rest[0] || 0), last = Number(rest[1] || 2250);
  fs.writeFileSync(out + '.edl.json', JSON.stringify(await page.evaluate(() => window.EDL)));
  const ffmpeg = spawn('ffmpeg', [
    '-y', '-loglevel', 'error', '-f', 'image2pipe', '-framerate', String(fps), '-c:v', 'png', '-i', '-',
    '-c:v', 'libx264', '-preset', 'veryfast', '-crf', '8', '-pix_fmt', 'yuv444p', out,
  ], { stdio: ['pipe', 'inherit', 'inherit'] });
  for (let f = first; f < last; f++) {
    await page.evaluate((f) => window.render(f), f);
    const png = await page.screenshot({ type: 'png' });
    if (!ffmpeg.stdin.write(png)) await new Promise((r) => ffmpeg.stdin.once('drain', r));
    if ((f - first) % 150 === 0) console.error(`${out}: frame ${f}`);
  }
  ffmpeg.stdin.end();
  await new Promise((r) => ffmpeg.on('close', r));
  await browser.close();
})();
