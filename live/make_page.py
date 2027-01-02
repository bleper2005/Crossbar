"""Writes src/page.html in the look of crossbar.bleepis.com. make_page.py <folder of that site>"""
import base64, pathlib, re, sys
S = pathlib.Path(sys.argv[1]); b = lambda f: base64.b64encode((S / f).read_bytes()).decode()
css = ((S / 'style.css').read_text('utf-8') + (S / 'view.css').read_text('utf-8').split('\n/*')[0]).replace('url(/mplus.woff2)', 'url(data:font/woff2;base64,' + b('mplus.woff2') + ')').replace('url(/waves.svg)', 'url(data:image/svg+xml;base64,' + b('waves.svg') + ')')
body = '''<div class="waves"></div>
<a class="corner" href="https://bleepis.com" aria-label="Bleepware, all projects"><img src="data:image/svg+xml;base64,%s" width="152" height="30" alt="Bleepware"></a>
<main>
<div class="top"><a href="https://crossbar.bleepis.com" aria-label="Crossbar"><img src="data:image/png;base64,%s" width="84" height="84" alt=""></a><h1>Crossbar Live</h1></div>
<p style="margin-top:36px">Friends, messages, achievements and leaderboards for <a href="https://crossbar.bleepis.com">Crossbar</a>. You join in the menu of Crossbar, with a gamertag. There is no multiplayer, and it has nothing to do with Xbox Live or Microsoft.</p>
<h2>What is stored</h2>
<ul>
<li>Your gamertag, the number of your picture and your motto</li>
<li>Your friends, requests and blocked players</li>
<li>Messages with friends, the newest 500 for each friend. They are not encrypted on the server.</li>
<li>Your achievements and scores, the game you play right now and when you were last here</li>
<li>What you write when you report someone</li>
</ul>
<p style="margin-top:14px">No email, no password and no real name. Your network address is only used to stop spam and is not saved.</p>
<h2>Who sees it</h2>
<p>Only friends see your status, games and achievements. Everyone who types your gamertag can find it and your picture. In leaderboards of games, other players see your gamertag and score.</p>
<h2>Delete it</h2>
<p>In Crossbar, open Crossbar Live, Account, Delete Account. Everything about you is removed at once. If you reported someone, the report stays, but without you in it. Backup copies are gone after seven days.</p>
</main>''' % (b('bleepware.svg'), b('icon.png'))
pathlib.Path(__file__).with_name('src').joinpath('page.html').write_text(f'<!doctype html>\n<html lang="en">\n<head>\n<meta charset="utf-8">\n<meta name="viewport" content="width=device-width, initial-scale=1">\n<title>Crossbar Live</title>\n<style>{css}</style>\n</head>\n<body>\n{body}\n</body>\n</html>\n', 'utf-8', newline='\n')
