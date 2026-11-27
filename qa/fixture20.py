# Builds a fake browser profile tree for the import tests (Chrome with two named profiles + Firefox).
import json, os, sqlite3, sys, time
r = sys.argv[1]
now_chrome = int((time.time() + 11644473600) * 1000000)
def chrome(folder, sites):
    d = os.path.join(r, 'Chrome', folder); os.makedirs(os.path.join(d, 'Network'), exist_ok=True)
    marks = [{"type": "url", "url": u, "name": t} for u, t, _ in sites[:3]]
    if len(sites) > 3: marks.insert(1, {"type": "folder", "name": "Gry", "children": [{"type": "url", "url": u, "name": t} for u, t, _ in sites[3:5]]})
    json.dump({"roots": {"bookmark_bar": {"name": "Pasek", "children": marks}, "other": {"name": "Inne", "children": []}}}, open(os.path.join(d, 'Bookmarks'), 'w'))
    c = sqlite3.connect(os.path.join(d, 'History'))
    c.execute('CREATE TABLE urls(id INTEGER PRIMARY KEY,url TEXT,title TEXT,visit_count INTEGER,typed_count INTEGER,last_visit_time INTEGER,hidden INTEGER)')
    for i, (u, t, n) in enumerate(sites):
        c.execute('INSERT INTO urls(url,title,visit_count,typed_count,last_visit_time,hidden) VALUES(?,?,?,?,?,0)', (u, t, n, 0, now_chrome - i * 1000000))
    c.commit(); c.close()
    c = sqlite3.connect(os.path.join(d, 'Network', 'Cookies'))
    c.executescript("CREATE TABLE meta(key TEXT,value TEXT);INSERT INTO meta VALUES('version','23');CREATE TABLE cookies(host_key TEXT,name TEXT,value TEXT,path TEXT,expires_utc INTEGER,is_secure INTEGER,is_httponly INTEGER,samesite INTEGER,encrypted_value BLOB);")
    c.execute('INSERT INTO cookies VALUES(?,?,?,?,?,?,?,?,?)', ('.example.com', 'sid', 'abc123', '/', now_chrome + 86400 * 1000000 * 30, 1, 1, 1, b''))
    c.execute('INSERT INTO cookies VALUES(?,?,?,?,?,?,?,?,?)', ('.example.org', 'locked', '', '/', now_chrome + 86400 * 1000000 * 30, 1, 1, 1, b'v20' + b'x' * 40))
    c.commit(); c.close()
os.makedirs(os.path.join(r, 'Chrome'), exist_ok=True)
json.dump({"profile": {"info_cache": {"Default": {"name": "Praca"}, "Profile 1": {"name": "Prywatny"}}}}, open(os.path.join(r, 'Chrome', 'Local State'), 'w'))
chrome('Default', [('https://www.youtube.com/watch?v=1', 'YouTube', 40), ('https://github.com/rust-lang', 'GitHub - rust', 25), ('https://wikipedia.org/wiki/Orbit', 'Orbita – Wikipedia', 12), ('https://news.ycombinator.com/', 'Hacker News', 9), ('https://example.com/a', 'Przykład', 3)])
chrome('Profile 1', [('https://www.allegro.pl/', 'Allegro', 8), ('https://onet.pl/', 'Onet', 4)])
fd = os.path.join(r, 'Firefox', 'abcd.default-release'); os.makedirs(fd, exist_ok=True)
open(os.path.join(r, 'profiles.ini'), 'w').write('[Profile0]\nName=Domowy\nPath=Profiles/abcd.default-release\n')
c = sqlite3.connect(os.path.join(fd, 'places.sqlite'))
c.executescript("CREATE TABLE moz_places(id INTEGER PRIMARY KEY,url TEXT,title TEXT,last_visit_date INTEGER,visit_count INTEGER,hidden INTEGER,frecency INTEGER);CREATE TABLE moz_bookmarks(id INTEGER PRIMARY KEY,fk INTEGER,parent INTEGER,type INTEGER,title TEXT,guid TEXT,position INTEGER);INSERT INTO moz_bookmarks(id,fk,parent,type,title,guid,position) VALUES(10,NULL,0,2,'','root________',0),(11,NULL,10,2,'toolbar','toolbar_____',0),(12,NULL,11,2,'Prace','f1',1);")
c.execute('INSERT INTO moz_places(url,title,last_visit_date,visit_count,hidden,frecency) VALUES(?,?,?,?,0,?)', ('https://mozilla.org/', 'Mozilla', int(time.time() * 1000000), 5, 500))
c.execute('INSERT INTO moz_bookmarks(fk,parent,type,title,guid,position) VALUES(1,12,1,?,?,0)', ('Mozilla','b1'))
c.commit(); c.close()
print('fixture ok')
