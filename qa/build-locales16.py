"""Build-time translations of static UI copy only; no runtime translation service.

Input is extracted from tracked src/ui files. Profiles, browsing data and user files
are never read. Cached results make subsequent builds reproducible and offline.
"""
import concurrent.futures, json, re, time, urllib.request, urllib.parse
from pathlib import Path

root=Path(__file__).resolve().parent.parent
sources=json.loads((root/'work/locale-sources16.json').read_text(encoding='utf-8'))
cache_path=root/'work/translation-cache16.json'
cache=json.loads(cache_path.read_text(encoding='utf-8')) if cache_path.exists() else {}
languages=['en','pl','es','ru','de']

def protect(text):
    return re.sub(r'\bOrbit\b','ORBITBRAND',text.replace('Orbit Known','ORBITKNOWN'))
def restore(text):
    text=re.sub(r'ORBIT\s*BRAND','Orbit',text,flags=re.I)
    text=re.sub(r'ORBIT\s*KNOWN','Orbit Known',text,flags=re.I)
    return re.sub(r'\{\s*(\d+)\s*\}',r'{\1}',text.strip())
def request_text(text,source,target):
    url='https://translate.googleapis.com/translate_a/single?'+urllib.parse.urlencode({'client':'gtx','sl':source,'tl':target,'dt':'t','q':text})
    for attempt in range(5):
        try:
            req=urllib.request.Request(url,headers={'User-Agent':'Orbit-UI-localization-build/0.16'})
            with urllib.request.urlopen(req,timeout=25) as response:data=json.load(response)
            return ''.join(part[0] for part in data[0] if part and part[0])
        except Exception:
            if attempt==4:raise
            time.sleep(min(2**attempt,8))
def translate_job(job):
    source,target,items=job
    marked='\n'.join(f'ZX{i:04d}ZX {protect(text)}' for i,text in enumerate(items))
    translated=request_text(marked,source,target)
    markers=list(re.finditer(r'ZX\s*(\d{4})\s*ZX',translated,re.I))
    result={}
    for index,marker in enumerate(markers):
        i=int(marker[1]);end=markers[index+1].start() if index+1<len(markers) else len(translated)
        if i<len(items):result[items[i]]=restore(translated[marker.end():end])
    for text in items:
        value=result.get(text,'')
        if not value or sorted(re.findall(r'\{\d+\}',text))!=sorted(re.findall(r'\{\d+\}',value)):
            result[text]=restore(request_text(protect(text),source,target))
        if not result[text] or len(result[text])>6500:raise ValueError('Invalid translated label')
    return target,result

jobs=[]
for target in languages:
    cache.setdefault(target,{})
    for source,items in sources.items():
        if source==target:
            cache[target].update({s:s for s in items});continue
        missing=[s for s in items if s not in cache[target]]
        chunk=[];length=0
        for text in missing:
            if chunk and length+len(text)>1700:jobs.append((source,target,chunk));chunk=[];length=0
            chunk.append(text);length+=len(text)+12
        if chunk:jobs.append((source,target,chunk))
print(f'Translating {len(jobs)} batches of static interface copy.',flush=True)
with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
    futures=[pool.submit(translate_job,job) for job in jobs]
    for n,future in enumerate(concurrent.futures.as_completed(futures),1):
        target,result=future.result();cache[target].update(result)
        cache_path.write_text(json.dumps(cache,ensure_ascii=False,indent=2),encoding='utf-8')
        if n%10==0 or n==len(jobs):print(f'{n}/{len(jobs)} batches ready.',flush=True)

# Product terminology reviewed explicitly; proper names are preserved.
overrides={
 'Nowa karta Orbit':['New Orbit tab','Nowa karta Orbit','Nueva pestaña de Orbit','Новая вкладка Orbit','Neuer Orbit-Tab'],
 'Orbit Control — zasoby i karty':['Orbit Control — resources and tabs','Orbit Control — zasoby i karty','Orbit Control — recursos y pestañas','Orbit Control — ресурсы и вкладки','Orbit Control — Ressourcen und Tabs'],
 'Welcome to your Orbit.':['Welcome to your Orbit.','Witaj w Orbit.','Bienvenido a tu Orbit.','Добро пожаловать в Orbit.','Willkommen in deinem Orbit.'],
 'A place with your name.':['A place with your name.','Twój profil, po Twojemu.','Un espacio con tu nombre.','Ваше личное пространство.','Dein persönlicher Bereich.'],
 'Find your kind of light.':['Find your kind of light.','Wybierz swój wygląd.','Elige tu estilo.','Выберите оформление.','Finde deinen Stil.'],
 'Start somewhere familiar.':['Start somewhere familiar.','Zabierz ze sobą swoje dane.','Empieza con lo que conoces.','Перенесите привычные данные.','Nimm Vertrautes mit.'],
 'You’re ready to explore.':['You’re ready to explore.','Wszystko gotowe do odkrywania.','Todo listo para explorar.','Всё готово к открытиям.','Bereit zum Entdecken.'],
 'Browser logo':['Browser logo','Logo przeglądarki','Logotipo del navegador','Логотип браузера','Browser-Logo'],
 'Window density':['Window density','Gęstość interfejsu','Densidad de la interfaz','Плотность интерфейса','Oberflächendichte'],
 'Interface sounds':['Interface sounds','Dźwięki interfejsu','Sonidos de la interfaz','Звуки интерфейса','Oberflächenklänge'],
 'Getting-started tips':['Getting-started tips','Wskazówki na początek','Consejos para empezar','Советы для начала','Tipps zum Einstieg'],
 'Keep Orbit close':['Keep Orbit close','Orbit zawsze pod ręką','Orbit siempre a mano','Orbit всегда под рукой','Orbit immer griffbereit'],
 'Skip setup':['Skip setup','Pomiń konfigurację','Omitir configuración','Пропустить настройку','Einrichtung überspringen'],
 'Start browsing':['Start browsing','Zacznij przeglądać','Empezar a navegar','Начать просмотр','Surfen starten'],
 'Continue':['Continue','Dalej','Continuar','Продолжить','Weiter'],
 'Back':['Back','Wstecz','Atrás','Назад','Zurück'],
 'Preview sound':['Preview sound','Odsłuchaj dźwięk','Escuchar sonido','Прослушать звук','Klang anhören'],
 'Subtle tab sounds':['Subtle tab sounds','Subtelne dźwięki kart','Sonidos suaves de pestañas','Тихие звуки вкладок','Dezente Tab-Klänge'],
 'Browser theme':['Browser theme','Motyw przeglądarki','Tema del navegador','Тема браузера','Browser-Theme'],
 'Website appearance':['Website appearance','Wygląd stron','Apariencia de los sitios','Оформление сайтов','Website-Darstellung'],
 'Your data':['Your data','Twoje dane','Tus datos','Ваши данные','Deine Daten'],
 'The essentials':['The essentials','Podstawy','Lo esencial','Основное','Das Wichtigste'],
 'Ready':['Ready','Gotowe','Listo','Готово','Fertig'],
 'Welcome':['Welcome','Powitanie','Bienvenida','Приветствие','Willkommen'],
 'Set as default':['Set as default','Ustaw jako domyślną','Establecer como predeterminado','Сделать браузером по умолчанию','Als Standard festlegen'],
 'Check for updates':['Check for updates','Sprawdź aktualizacje','Buscar actualizaciones','Проверить обновления','Nach Updates suchen'],
 'Open updates':['Open updates','Otwórz aktualizacje','Abrir actualizaciones','Открыть обновления','Updates öffnen'],
 'Installed version':['Installed version','Zainstalowana wersja','Versión instalada','Установленная версия','Installierte Version'],
 'What’s new':['What’s new','Co nowego','Novedades','Что нового','Neuigkeiten'],
 'Themes':['Themes','Motywy','Temas','Темы','Themes'],
 'Motywy':['Themes','Motywy','Temas','Темы','Themes'],
 'Motywy przeglądarki':['Browser themes','Motywy przeglądarki','Temas del navegador','Темы браузера','Browser-Themes'],
 'Ustawienia':['Settings','Ustawienia','Configuración','Настройки','Einstellungen'],
 'Wygląd':['Appearance','Wygląd','Apariencia','Внешний вид','Darstellung'],
 'Nowa karta':['New tab','Nowa karta','Nueva pestaña','Новая вкладка','Neuer Tab'],
 'Zakładki':['Bookmarks','Zakładki','Marcadores','Закладки','Lesezeichen'],
 'Pobrane':['Downloads','Pobrane','Descargas','Загрузки','Downloads'],
 'Historia':['History','Historia','Historial','История','Chronik'],
 'Rozszerzenia':['Extensions','Rozszerzenia','Extensiones','Расширения','Erweiterungen'],
 'Pasek zakładek':['Bookmarks toolbar','Pasek zakładek','Barra de marcadores','Панель закладок','Lesezeichen-Symbolleiste'],
 'Anuluj':['Cancel','Anuluj','Cancelar','Отмена','Abbrechen'],
 'Zapisz':['Save','Zapisz','Guardar','Сохранить','Speichern'],
 'Zamroź':['Freeze','Zamroź','Congelar','Заморозить','Einfrieren'],
 'Odmroź':['Unfreeze','Odmroź','Descongelar','Разморозить','Auftauen'],
 'Uśpij':['Sleep','Uśpij','Suspender','Усыпить','Ruhen lassen'],
 'Zwolnij':['Free memory','Zwolnij','Liberar memoria','Освободить память','Speicher freigeben'],
 'Przypnij':['Pin','Przypnij','Fijar','Закрепить','Anheften'],
 'Odepnij':['Unpin','Odepnij','Desfijar','Открепить','Lösen'],
 'Obraz w obrazie':['Picture in picture','Obraz w obrazie','Imagen en imagen','Картинка в картинке','Bild im Bild'],
 'Powiększenie':['Zoom','Powiększenie','Zoom','Масштаб','Zoom'],
 'Dodaj skrót':['Add shortcut','Dodaj skrót','Añadir acceso directo','Добавить ярлык','Verknüpfung hinzufügen'],
 'Automatic':['Automatic','Automatyczna','Automática','Автоматически','Automatisch'],
 'System':['System','Systemowy','Sistema','Системная','System'],
 'Light':['Light','Jasny','Claro','Светлая','Hell'],
 'Dark':['Dark','Ciemny','Oscuro','Тёмная','Dunkel'],
 'Appearance':['Appearance','Wygląd','Apariencia','Внешний вид','Darstellung'],
 'Languages':['Languages','Języki','Idiomas','Языки','Sprachen'],
 'Browser language':['Browser language','Język przeglądarki','Idioma del navegador','Язык браузера','Browsersprache'],
 'Orbit updates':['Orbit updates','Aktualizacje Orbit','Actualizaciones de Orbit','Обновления Orbit','Orbit-Updates'],
}
for source,values in overrides.items():
    for language,value in zip(languages,values):cache[language][source]=value
for key in ['Orbit','Orbit Known','OLED','Google','DuckDuckGo','Bing','GitHub','WebView2']:
    for language in languages:cache[language][key]=key
keys=set().union(*sources.values())|set(overrides)|{'Orbit','Orbit Known','OLED','Google','DuckDuckGo','Bing','GitHub','WebView2'}
output={language:{key:cache[language][key] for key in sorted(keys) if key in cache[language]} for language in languages}
for language in languages:
    assert set(output[language])==keys,(language,len(keys-set(output[language])))
(root/'ui/locales16.js').write_text('window.ORBIT_LOCALES='+json.dumps(output,ensure_ascii=False,separators=(',',':'))+';\n',encoding='utf-8')
print({language:len(values) for language,values in output.items()},flush=True)
