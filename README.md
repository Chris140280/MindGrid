# MindGrid

Modernes **Open-Source-Notizprogramm (MIT)** für **Windows 11 (x64 / AMD64)**, entwickelt in Rust (`eframe` / `egui` + `rusqlite`).

**Ersteller:** CHFDev (Christian Franke)

## Funktionen

- **Zwei-Fenster-Layout**:
  - **Links**: Hierarchische Datumsübersicht (**Jahr → Monat → Tag** mit Eintragszähler, umschaltbar zwischen *neueste zuerst* und *älteste zuerst*), Volltextsuche, Symbol-Filter, frei wählbare Treffer-Sortierung (Datum, Inhalt, Symbol, Autor) und direkter Datumssprung. Suchtreffer können per Rechtsklick gelöscht werden.
  - **Rechts**: Tagesnotizen mit Uhrzeit (`HH:MM`), Markdown-Vorschau, Inline-Bearbeitung, Kopierfunktion und Schnell-Editor (`Strg+Enter` zum Speichern).
- **Notizen nachträglich bearbeiten**: Jede gespeicherte Notiz bleibt jederzeit editierbar — über den *Bearbeiten*-Button an der Notiz, per Rechtsklick (*Bearbeiten*) oder per Doppelklick auf die Notizkarte (öffnet den frei vergrößerbaren Editor). Beim Bearbeiten lassen sich Datum, Uhrzeit, Symbol, Sprache und Inhalt ändern; ein geändertes Datum verschiebt die Notiz auf den anderen Tag (die Ansicht springt mit).
- **Kalender**: Umschaltbare Monatskalender-Ansicht (Button *Kalender* in der Kopfzeile; Einstellung wird gespeichert). Das Grid (Woche ab Montag) zeigt pro Tag farbige Termin-Balken mit Uhrzeit und Titel sowie eine Notizanzahl; Heute und der gewählte Tag sind hervorgehoben. Monatsnavigation mit Pfeilen und *Heute*-Sprung. Das rechte Tagespanel listet alle Termine und Notizen des gewählten Tags mit Markdown-Vorschau und Bearbeiten/Löschen direkt vor Ort.
- **Termine**: Eigene Terminverwaltung in der SQLite-Datenbank (Tabelle `appointments`) mit Titel, Datum, Start- und optionaler Endzeit sowie Markdown-Notizen zum Termin. Termine werden im Termin-Editor-Fenster angelegt und bearbeitet; Endzeiten müssen nach den Startzeiten liegen. Über die Buttons *iCal Export* / *iCal Import* in der Kalender-Kopfzeile lassen sich alle Termine als `.ics`-Datei (RFC 5545) exportieren bzw. Termine aus `.ics`-Dateien importieren — kompatibel mit Outlook, Google Calendar und anderen Kalendern.
- **Frei vergrößerbare Editor-Fenster**: Notizen (neu und bestehend, inkl. Code-Editor mit Syntax-Hervorhebung) und Termine lassen sich in eigenen Fenstern bearbeiten, die sich an den Rändern frei in der Größe ziehen lassen; der Notiz-Editor hat zusätzlich einen *Maximieren*-Knopf für Vollbildbreite. Der große Editor bearbeitet denselben Text wie der Inline-Editor, `Strg+Enter` speichert auch dort.
- **Auto-Speichern beim Beenden**: Beim Schließen der App werden offene Eingaben automatisch in die Datenbank geschrieben — eine angefangene neue Notiz (inkl. angehängter Dateien), eine laufende Notiz-Bearbeitung und ein offener Termin-Entwurf gehen so nicht verloren. Nicht auswertbare Felder (z. B. ungültige Uhrzeit) werden mit sinnvollen Fallbacks gesichert bzw. übersprungen.
- **Zwischenablage**: Notiz-Inhalte kopieren (Schaltfläche, Rechtsklick-Menü oder `Strg+C` in Textfeldern) und per Schaltfläche oder `Strg+V` einfügen — ein Bild in der Zwischenablage wird automatisch als Anhang übernommen.
- **Gespeicherte Suchen**: Wiederkehrende Suchbegriffe lassen sich über den Speichern-Button am Suchfeld benennen und ablegen; gespeicherte Suchen werden per Klick geladen oder gelöscht (in der Konfiguration persistiert).
- **Globaler Hotkey**: `Win+Shift+N` (Windows) bzw. `Cmd+Alt+N` (macOS) fokussiert MindGrid von überall und öffnet direkt den Notiz-Composer für eine Schnell-Notiz.
- **Anhänge**: Bilder (PNG, JPG, GIF, WebP, BMP), PDFs und andere Dokumente pro Notiz ablegen (Symbolleisten-Button oder Rechtsklick-Menü). Bilder erscheinen als Vorschau, Dokumente als Karteikarte; Öffnen mit dem jeweils verknüpften Windows-Programm. Anhänge werden als BLOB in der SQLite-Datenbank gespeichert und mit der Notiz (inkl. Tageslöschung) automatisch mitgelöscht.
- **Code-Editor**: Pro Notiz eine von 16 Sprachen wählbar (Rust, Python, JavaScript, TypeScript, Java, C, C++, C#, Go, SQL, Bash/Shell, HTML, XML, CSS, JSON, YAML). Der Editor bietet monospaced Eingabe mit live gesetzter Syntax-Hervorhebung (Schlüsselwörter, Typen, Strings, Zahlen, Kommentare, HTML-Tags, JSON-/YAML-Schlüssel) und horizontalem Scrollen statt Zeilenumbruch; die Notiz-Karte zeigt den Code als farbige Vorschau mit Zeilennummern. Sprachauswahl über ComboBox (`Text (Markdown)` = normales Textverhalten); die Sprache wird in der Datenbank (`notes.code_language`) gespeichert und beim Markdown-Export/Import als leeres Feld behandelt.
- **Theming**: 24 integrierte Themes (*Dunkel (Slate)*, *Hell (Modern)*, *Nord*, *Sepia*, *Tokyo Night*, *Catppuccin Mocha*, *Dracula*, *Solarized Light*, *Gruvbox (hell/dunkel)*, *Solarized Dark*, *One Dark*, *Monokai*, *Rosé Pine*, *Everforest*, *GitHub Hell*, *Transparent dunkel/hell*, *Kanagawa*, *Night Owl*, *Ayu Mirage*, *Palenight*, *Synthwave '84*, *Ayu (Hell)*) sowie 17 wählbare Akzentfarben (*Indigo*, *Smaragd*, *Bernstein*, *Rose*, *Himmelblau*, *Teal*, *Orange*, *Fuchsia*, *Limette*, *Rot*, *Cyan*, *Violett*, *Pink*, *Koralle*, *Gold*, *Petrol*, *Schiefer*) — 408 Kombinationen. Alle Themes erfüllen WCAG AA (Kontrast ≥ 4.5:1, per Test geprüft).
- **Wissensdatenbank (Wiki)**: Umschaltbare Artikel-Ansicht (Button *Wissen* in der Kopfzeile; Einstellung wird gespeichert). Artikel bestehen aus Titel (eindeutig, wie in Wikipedia), optionaler Kategorie und Markdown-Inhalt. `[[Doppelklammern]]` im Text verlinken andere Artikel — klickbare Links direkt im Fließtext; fehlende Artikel lassen sich beim Klick sofort anlegen. Unter jedem Artikel stehen **Verweise** (ausgehende Links) und **Backlinks** („Wird verlinkt von"). Artikel werden in der SQLite-Tabelle `articles` gespeichert, sind durchsuchbar (Titel, Kategorie, Inhalt) und mehrclientsicher (optimistische Sperre wie bei Notizen).
- **Symbole für Notizen**: 20 vordefinierte Symbole (`📝`, `💡`, `✅`, `⚠️`, `🔥`, `📌`, `📅`, `💬`, `🐛`, `🔍`, `⭐`, `🎯`, `🚀`, `📚`, `📁`, `⏰`, `👥`, `💻`, `📎`, `😊`) zum Kategorisieren und Filtern. In den Einstellungen (Tab *Design*) wählbares **Symbol-Set**: *Modern* (farbige Lucide-Vektorglyphen, Standard), *Emoji* sowie fünf hochauflösende Open-Source-Vektor-Sets — *Outline*, *Gefüllt*, *Dünn*, *Duotone*, *Fett* (eigene MIT-SVGs in `assets/symbols/`, zur Laufzeit per resvg in scharfe Texturen gerendert und an die Akzentfarbe angepasst).
- **Markdown (`.md`) Import & Export**:
  - Export des ausgewählten Tages oder aller Notizen als strukturierte `.md`-Datei (`# JJJJ-MM-TT`, `## HH:MM Symbol`).
  - Weitere Exportformate: Der ausgewählte Tag lässt sich als **HTML-Seite** (`Tag .html`) und als **PDF-Dokument** (`Tag .pdf`, A4 mit Seitenumbruch) exportieren; einzelne Notizen zusätzlich über das Rechtsklick-Menü („Als HTML/PDF exportieren“).
  - Import beliebiger `.md`-Dateien (inkl. automatischer Erkennung von Datums- und Zeitüberschriften).
  - Beim ZIP-Import wird die Ordner- und Datumsstruktur des Archivs ausgelesen (`2024/03/15-Notizen.md`, `2024-03/15/foo.md`, `Journal/2024-03-15/tagebuch.md`, auch mit Monatsnamen wie `2024/März`), sodass importierte Notizen nach Jahr, Monat und Tag chronologisch einsortiert werden. Rangfolge: Datum im Dateinamen → Ordnerstruktur → Datumsüberschrift im Inhalt → ausgewählter Tag.
- **SiYuan-Import (`.sy.zip`)**: Über den Datenbank-Button in der Symbolleiste lassen sich SiYuan-Exports („Exportieren → .sy.zip") importieren. Jedes Dokument (`.sy`-Datei) wird zu einer MindGrid-Notiz: Der SiYuan-Block-DOM wird in Markdown umgewandelt (Überschriften, Listen/Aufgaben, Zitate, Codeblöcke mit Sprache, Tabellen, Formeln, Fett/Kursiv/Code/Links/Tags), der Dokumenttitel wird als erste Überschrift übernommen, das Erstellungsdatum des Dokuments bestimmt Notiz-Datum und -Uhrzeit; fehlen die Metadaten, wird Datum und Uhrzeit aus der Ordnerstruktur des Exports gelesen (Dokument-ID-Präfix `20240315103000-abc` bzw. Tagesnotiz-Ordner `2024-03-15`). Bilder aus dem `assets/`-Ordner des Exports werden automatisch als Anhänge an die jeweilige Notiz gehängt.
- **Gemeinsame Projekte (Mindmaps)**: Umschaltbare Projekt-Ansicht (Button *Projekte* in der Kopfzeile). Projekte bestehen aus einer Mindmap, die in der gemeinsamen SQLite-Datenbank liegt und von mehreren Nutzern gleichzeitig bearbeitet wird: Knoten anlegen (Unterknoten per `Tab` bzw. Button, Geschwister per `Enter`), per Doppelklick direkt auf dem Knoten umbenennen (Markdown: Überschriften, Listen, Todos, Code, **Tabellen** werden gerendert), verschieben (Position wird geteilt gespeichert), einfärben, samt Unterknoten löschen (mit Bestätigung) und per *Auto-Layout* als Baum anordnen. Canvas mit Zoom (Mausrad) und Schwenken (Ziehen der Fläche). **Präsenz**: Ein Heartbeat zeigt pro Projekt, wer gerade dabei ist (Seitenliste) und an welchem Knoten der jeweilige Nutzer arbeitet (farbiger Badge); Text-/Farbänderungen nutzen eine optimistische Sperre, Positionen und Layout gelten als „letzte Änderung gewinnt". Änderungen werden im Sync-Intervall automatisch an alle Clients verteilt.
- **Netzlaufwerk- & Multi-Client-Unterstützung**:
  - Speicherung in einer Open-Source-SQLite-Datenbank (Public Domain), direkt in die `.exe` kompiliert.
  - Konfiguriert für gemeinsamen Zugriff mehrerer Clients auf Netzlaufwerken (SMB / UNC-Pfade wie `Z:\MindGrid\mindgrid.db` oder `\\SERVER\Share\mindgrid.db`) mit `PRAGMA journal_mode = DELETE`, `PRAGMA synchronous = FULL` und `PRAGMA busy_timeout = 5000`.
  - Automatische Erkennung externer Änderungen (`PRAGMA data_version`) im konfigurierbaren Intervall.
- **Backup & Wiederherstellung**: Selektives Sichern von Datenbank und/oder Einstellungen als ZIP-Archiv (konsistenter SQLite-Snapshot per `VACUUM INTO`, sicher auch bei gleichzeitigen Netzwerk-Zugriffen) — manuell per *Jetzt sichern* im Einstellungs-Dialog oder zeitgesteuert automatisch (täglich/wöchentlich zur wählbaren Uhrzeit; verpasste Termine beim nächsten Start nachgeholt). Aufbewahrungsanzahl einstellbar (alte Archive werden automatisch gelöscht), Backup-Ordner frei wählbar. Wiederherstellung aus einem Archiv per *Wiederherstellen…* — mit automatischem Sicherheits-Backup des aktuellen Zustands vor dem Überschreiben.

## Kompilieren (Windows 11 x64)

```powershell
cargo test
cargo build --release
```

Die fertige native x64-Datei liegt anschließend unter:
`target\release\mindgrid.exe`

## Kompilieren (macOS Apple Silicon)

```bash
cargo test
cargo build --release
```

Die fertige native arm64-Datei liegt anschließend unter:
`target/release/mindgrid`

Als macOS-App-Bundle paketieren (Info.plist + Icon nach `dist/MindGrid.app`,
Binary nach `Contents/MacOS/mindgrid`, ad-hoc signieren) und optional als DMG:

```bash
codesign --force --deep --sign - dist/MindGrid.app
hdiutil create -volname "MindGrid" -srcfolder dist/MindGrid.app -ov -format UDZO dist/MindGrid-arm64.dmg
```

Hinweise zur macOS-Variante: Tastenkürzel nutzen die Cmd-Taste (z. B.
`Cmd+Enter` zum Speichern), Erinnerungen erscheinen als native
Benachrichtigungen, der Updater lädt Disk-Images (`.dmg`). Ohne
Apple-Developer-Signatur beim ersten Start Rechtsklick → *Öffnen* wählen.

## Setup-Installer bauen (Inno Setup)

Voraussetzung: [Inno Setup 6](https://jrsoftware.org/isdl.php) ist installiert.

```powershell
cargo build --release
& "C:\Program Files (x86)\Inno Setup 6\ISCC.exe" installer\MindGrid.iss
```

Die fertige Setupdatei liegt anschließend unter:
`dist\mindgrid-setup.exe`

Das Setup installiert pro Benutzer nach `%LOCALAPPDATA%\Programs\MindGrid` und
unterstützt Silent-Upgrades (`/VERYSILENT /NORESTART /CLOSEAPPLICATIONS`), die der
automatische Updater der App verwendet.
