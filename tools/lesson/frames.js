// Photographs tools/lesson/page.html (Playwright's Chromium), for
// tools/lesson.py. <work> is the folder with timeline.js, the clips and
// the picture of the drills.
//   node frames.js <work> frames <folder> <first> <end>   frames first..end-1, <folder>/00000.jpg…
//   node frames.js <work> still <file.jpg> <seconds>       one still without the caption (the cover)
const { chromium } = require('playwright');
const path = require('path');

(async () => {
  const [work, what, out, a, b] = process.argv.slice(2);
  const browser = await chromium.launch({
    args: ['--allow-file-access-from-files', '--font-render-hinting=none'],
  });
  const page = await browser.newPage({ viewport: { width: 1080, height: 1920 }, deviceScaleFactor: 1 });
  page.on('console', (m) => console.log('page:', m.text()));
  page.on('pageerror', (e) => console.log('page error:', e.message));
  const folder = 'file://' + path.resolve(work) + '/';
  await page.goto('file://' + path.join(__dirname, 'page.html') + '?work=' + encodeURIComponent(folder));
  await page.addScriptTag({ path: path.join(work, 'timeline.js') });
  const fps = await page.evaluate(() => TL.fps);
  if (what === 'still') {
    await page.evaluate((t) => window.render(t), Number(a));
    await page.evaluate(() => { document.getElementById('cap').style.display = 'none'; });
    await page.screenshot({ path: out, type: 'jpeg', quality: 95 });
  } else {
    for (let f = Number(a); f < Number(b); f++) {
      await page.evaluate((t) => window.render(t), f / fps);
      const name = String(f).padStart(5, '0') + '.jpg';
      await page.screenshot({ path: path.join(out, name), type: 'jpeg', quality: 94 });
    }
  }
  await browser.close();
})();
