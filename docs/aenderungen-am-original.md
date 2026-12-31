# Änderungen am Original

VectorDraft baut auf VectorCraft 0.27.0 auf (MIT/Apache-2.0). Diese Liste nennt jede Datei des
Originals, die für den eigenen Namen, das eigene Symbol und den eigenen Mac-Bau geändert wurde. Sie
hilft beim Übernehmen späterer VectorCraft-Versionen: Nur an diesen Stellen kann es Konflikte geben.

Die Schnitt-Funktionen liegen in eigenen Dateien. Wo das Original dafür ergänzt wurde, steht am Ende
unter „Schnitt-Funktionen“.

## Eigener Name, eigene Kennung, eigene Ordner

Damit VectorDraft neben einem VectorCraft installiert sein kann und keine Einstellungen teilt.

| Datei | Was und warum |
|---|---|
| `crates/ui-egui/src/os_window.rs` | Name „VectorDraft“ und Kennung `de.vectordraft.app` für Fenster und System. Die wichtigste Stelle. Für die Farbschemata meldet sich das Programm weiter als `vectorcraft` (`THEME_APP_ID`), sonst fehlt zum Beispiel die kräftigere Farbe für markierten Text. |
| `crates/ui-egui/src/settings.rs` | Eigener Ordner für die Einstellungen der Oberfläche. |
| `crates/ui-egui/src/agents.rs` | Eigener Name für den Start von KI-Helfern und ihren Arbeitsordner. |
| `crates/mcp/src/agents.rs` | Dasselbe für den Steuerungs-Server; er sucht auf dem Mac das Programm `VectorDraft`. |
| `apps/vectorcraft/src/profile.rs` | Eigener Profilordner; darin liegen Einstellungen, Wiederherstellung und Steuerdateien. |
| `apps/vectorcraft/src/profile_root.rs` | Nur Tests an den neuen Ordner angepasst. |
| `apps/vectorcraft/src/prefs.rs` | Übernimmt keine alten Einstellungen von DrawCraft/VectorCraft mehr. |
| `apps/vectorcraft/src/main.rs` | Farbschema liegt im eigenen Ordner; keine Suche nach Updates beim Start. |
| `crates/engine/src/cmd/fileio/save.rs` | Vorlagenordner heißt „VectorDraft Templates“. |
| `crates/engine/src/prefs.rs` | Nur ein Kommentar zum Vorlagenordner. |
| `crates/engine/src/tests/save.rs` | Test an den Vorlagenordner angepasst. |
| `crates/engine/src/store/grant_keys.rs` | Eigener Eintrag im Schlüsselbund für Plugin-Rechte. |

## Was man im Programm sieht

| Datei | Was und warum |
|---|---|
| `crates/ui-egui/src/i18n.rs` | Ersetzt „VectorCraft“ beim Nachschlagen der Texte durch „VectorDraft“. So bleiben die vielen Texte und Übersetzungen unverändert. |
| `crates/ui-egui/src/i18n/de.tsv` | Zwei neue deutsche Zeilen. |
| `crates/ui-egui/src/i18n/tests.rs` | Tests dazu. |
| `crates/ui-egui/src/menus/model.rs` | Programmmenü zeigt den neuen Namen. |
| `crates/ui-egui/src/menus/native.rs` | Dasselbe für das Menü des Mac. |
| `crates/ui-egui/src/menus/tree.rs` | Ohne Discord, ArtCraft-Webseiten und „Nach Updates suchen“. |
| `crates/ui-egui/src/palette.rs` | Diese Befehle fehlen auch in der Befehlssuche. |
| `crates/ui-egui/src/community.rs` | Als einziger Link bleibt „VectorCraft on GitHub“ (die Quelle). |
| `crates/ui-egui/src/credits.rs` | Im Info-Fenster steht „Based on VectorCraft 0.27.0 (MIT/Apache-2.0)“. |
| `crates/ui-egui/src/canvas/home.rs` | Startseite ohne Discord-Link. |
| `crates/ui-egui/src/chrome.rs` | Obere Leiste ohne Discord-Knopf. |
| `crates/ui-egui/src/updates_ui.rs` | Suche nach Updates ist abgeschaltet; sie würde sonst Versionen des Originals anbieten. |
| `crates/ui-egui/src/brand.rs` | Nur ein Kommentar zum neuen Symbol. |
| `crates/ui-egui/src/custom_toolbars/items.rs` | Neuer Name in der Liste der Werkzeugleisten; ohne „Nach Updates suchen“. |
| `crates/ui-egui/src/prefs_dialog.rs` | Vorgeschlagener Dateiname „VectorDraft Preferences.json“. |
| `crates/ui-egui/src/shortcut_editor.rs` | Vorgeschlagener Dateiname „VectorDraft Shortcuts“. |
| `crates/ui-egui/src/screen_color.rs` | Neuer Name im Hinweis zur Bildschirmfarbe. |
| `crates/ui-egui/src/chrome/tests.rs` | Test angepasst. |
| `crates/ui-egui/src/custom_toolbars/items/tests.rs` | Test angepasst. |
| `crates/ui-egui/src/dialogs/save_options/tests.rs` | Test angepasst. |
| `crates/ui-egui/src/prefs_dialog/tests.rs` | Test angepasst. |
| `crates/ui-egui/src/tests/home.rs` | Test angepasst. |
| `crates/ui-egui/src/tests/nativemenu.rs` | Test angepasst. |
| `crates/ui-egui/src/tests/picks.rs` | Test angepasst. |
| `crates/ui-egui/src/tests/script_run.rs` | Test angepasst. |
| `crates/ui-egui/tests/safe_mode.rs` | Test angepasst. |

## Symbol und Logos

| Datei | Was und warum |
|---|---|
| `assets/app-icon/*.svg`, `*.png`, `*.ico`, `*.icns` und `assets/app-icon/hicolor/…` | Neues eigenes Symbol: ein Schnittteil mit Abnäher. Die Dateinamen sind gleich geblieben, damit nichts anderes geändert werden muss. |
| `assets/app-icon/README.md` | Beschreibt das neue Symbol. |
| `assets/app-icon/LICENSE.txt` | Lizenz und Herkunft des neuen Symbols. |
| `ASSETS.md` | Zeilen zum Symbol angepasst, Zeilen zu den entfernten Logos gestrichen. |
| `docs/brand/artcraft-*.png`, `*.svg` | Gelöscht: Logos von ArtCraft. Ihre Lizenztexte sind noch da. |
| `README.md` | Deutscher Abschnitt am Anfang, ohne ArtCraft-Logos, Absätze zum Symbol angepasst. |

## Mac-Programm und Bau

| Datei | Was und warum |
|---|---|
| `packaging/macos/Info.plist.in` | Name, Programmdatei, Symbol und Kennung. Der Dateityp gehört weiter dem Original und wird nur mitbenutzt. |
| `packaging/macos/package.sh` | Baut `VectorDraft.app`; ohne Hintergrundbild des Originals. |
| `packaging/macos/quicklook/Preview-Info.plist.in` | Eigene Kennung für die Vorschau im Finder. |
| `packaging/macos/quicklook/Thumbnail-Info.plist.in` | Eigene Kennung für die kleinen Vorschaubilder. |
| `packaging/macos/quicklook/check-finder.sh` | Prüfskript an Namen und Kennung angepasst. |
| `packaging/macos/quicklook/README.md` | Namen und Kennung angepasst. |
| `xtask/src/bundle.rs` | `cargo xtask bundle` baut `dist/VectorDraft.app`. |
| `xtask/src/main.rs` | Hilfetext; liest `ci.yml` am neuen Ort. |
| `xtask/src/shards.rs` | Liest `ci.yml` am neuen Ort. |
| `xtask/src/test_lint.rs` | Liest beide Ordner mit Abläufen. |
| `packaging/nightly-release-tests.py` | Liest die Abläufe am neuen Ort. |
| `.github/workflows/*` → `.github/workflows-original/*` | Alle Abläufe des Originals nur verschoben. Dort laufen sie nicht. |
| `.github/dependabot.yml` → `.github/workflows-original/dependabot.yml` | Verschoben, damit keine automatischen Änderungsvorschläge kommen. |

Neu dazugekommen sind `.github/workflows/mac-build.yml` (baut das Mac-Programm, nur von Hand
gestartet) und diese Datei.

## Was abgeschaltet ist

- Suche nach Updates, beim Start und im Menü.
- Links zu Discord und zu den ArtCraft-Webseiten in Menü, Startseite, Leiste und Info-Fenster.

Weiter möglich, aber nur nach ausdrücklicher Zustimmung im Programm: Sprachpakete vom
öffentlichen GitHub-Bereich des Originals laden.

## Wo noch „VectorCraft“ steht

- Im Info-Fenster und beim GitHub-Link, mit Absicht: Das Original wird genannt.
- Bei der Dateiendung `.vectorcraft`, damit Dateien in beiden Programmen aufgehen.
- In den Namen der Programmteile im Quelltext und beim Befehlszeilen-Programm `vectorcraft-cli`.
- In Protokollen und Absturzberichten, in Texten für KI-Helfer und Skripte, im Namen des
  mitgelieferten Tastensatzes, wenn man ihn als Datei ausgibt.
- In den Paketen für Windows, Linux, FreeBSD und Web. Sie werden hier nicht gebaut.
- In der englischen Anleitung unter `docs/`.

## Beim Übernehmen einer neuen VectorCraft-Version

1. Neue Abläufe unter `.github/workflows/` nach `.github/workflows-original/` verschieben.
2. Änderungen des Originals am Symbol nicht übernehmen.
3. In neuen Menüs und auf der Startseite nach neuen Links zu den Servern des Originals sehen.
4. Den Satz „Based on VectorCraft …“ prüfen: Er nimmt die Version aus `Cargo.toml`.

## Schnitt-Funktionen

Neu und ganz eigen sind `crates/schnitt-kern/`, `crates/tools/src/schnitt*`,
`crates/engine/src/cmd/schnitt*`, `crates/engine/tests/schnitt.rs`, `crates/ui-egui/src/schnitt*` und
`assets/icons/dc-schnitt-*.svg`. In diesen Dateien des Originals steht je eine kleine Ergänzung:

| Datei | Was und warum |
|---|---|
| `Cargo.toml`, `crates/tools/Cargo.toml`, `crates/engine/Cargo.toml`, `crates/ui-egui/Cargo.toml` | Der Schnitt-Kern als Baustein; `roxmltree` liest Seamly-Dateien (war schon Teil des Programms). |
| `xtask/src/layers.rs` | Der Schnitt-Kern steht für sich allein; das wird geprüft. |
| `crates/tools/src/lib.rs` | Bindet die Schnitt-Werkzeuge ein. Neu ist `Tool::options_set`: Ein Werkzeug kann sofort handeln, wenn im Fenster ein Wert geändert wird. |
| `crates/tools/src/addons.rs` | Die Schnitt-Werkzeuge als Gruppe in der Liste aller Werkzeuge. |
| `crates/tools/src/catalog.rs` | Ihre Beschreibungen. |
| `crates/tools/src/settings.rs` | Merkt sich, was „Beschriften“ zuletzt geschrieben hat. |
| `crates/engine/src/cmd.rs` | Meldet die Schnitt-Befehle an. |
| `crates/engine/src/cmd/plugin_call/reviewed.rs` | Plug-ins dürfen die Schnitt-Befehle nicht aufrufen. |
| `crates/engine/Cargo.toml` (Tests) | `roxmltree` liest in den Tests die SVG-Sammlung. |
| `crates/ui-egui/src/palette.rs` | Die Befehlssuche öffnet bei „SVG-Sammlung“, „Datei für die Mappe“ und „Schnittteile als DXF“ den Speichern-Dialog. |
| `crates/engine/src/cmd/draw2.rs`, `cmd/draw2/common.rs` | Zwei Hilfsfunktionen auch für die Schnitt-Befehle freigegeben. |
| `crates/engine/src/tooling.rs`, `lib.rs`, `session/documents.rs` | Ruft `Tool::options_set` auf und reicht weiter, was das Werkzeug dabei meldet. Nach einem gelungenen Schnitt-Befehl verschwindet die alte Meldung. `Session::tool_said` merkt sich, was ein Werkzeug zuletzt gemeldet hat, damit das Fenster es zeigen kann; Esc und eine geänderte Einstellung löschen die Meldung. Neu ist `UiRequest::Artboard`: Die Ansicht springt zu einer Zeichenfläche. |
| `crates/mcp/src/headless.rs`, `crates/ui-egui/src/canvas/tool_adapter.rs` | Kennen `UiRequest::Artboard`. Die Zeichenfläche zeigt rot, wo aufgeklappte Hälften übereinander liegen. |
| `crates/ui-egui/src/lib.rs`, `panels.rs`, `state.rs` | Das Fenster „Schnitt“. |
| `crates/ui-egui/src/menus/tree.rs`, `menus/run.rs`, `menus/state.rs`, `menus/ui_commands.rs`, `menus/tests.rs` | Das Menü „Schnitt“ und seine Befehle. „Schnittteile als DXF exportieren“ steht bei „Datei“ → „Exportieren“. |
| `crates/ui-egui/src/menus/tree.rs`, `menus/model.rs`, `menus/labels.rs`, `menus/invoke.rs`, `menus/native.rs`, `chrome.rs`, `app.rs`, `state.rs`, `palette.rs` | Das Menü „Makro“ mit den Grundschnitten aus dem Ordner, Unterordner als Untermenüs, die Formen eines Grundschnitts als ein Eintrag (eigene Dateien `schnitt/macro_menu.rs`, `macro_order.rs`); „Datei“ → „Importieren“ und die zwei Schnitt-Exporte unter „Exportieren“. |
| `crates/tools/src/xform/measure.rs`, `crates/ui-egui/src/canvas/overlays.rs`, `chrome/hints.rs` | Das Messen-Werkzeug zeigt beim Darüberfahren die Länge einer Linie (eigene Datei `schnitt/hover.rs`); seine Anzeige ist übersetzt. |
| `crates/ui-egui/src/dialogs/print.rs` | `open_with`: öffnet das Druckfenster mit den ausgelegten Blättern bei 100 %. |
| `crates/ui-egui/src/custom_toolbars/items.rs` | Die Werkzeuge für eigene Werkzeugleisten. |
| `crates/ui-egui/src/icon_data.rs` | Ihre Symbole. |
| `crates/ui-egui/src/chrome/hints.rs` | Ihre Hilfezeile am unteren Rand. |
| `crates/ui-egui/src/panel_docking.rs`, `panel_docking/tests.rs`, `layout_migration/tests.rs` | „Schnitt“ ist rechts von Anfang an der erste Reiter. |
| `crates/ui-egui/src/app/commands.rs` | Die Ansicht springt zum neuen Schritt und zum ersten ausgelegten Bogen. |
| `crates/ui-egui/src/canvas/overlays.rs` | Maße auf der Fläche mit Komma; zwei, die sich überdecken würden, stehen untereinander; die Meldung eines Schnitt-Werkzeugs neben dem Mauszeiger. |
| `crates/ui-egui/src/i18n.rs` | Der Platzhalter `{cm}` in Meldungen schreibt die Zahl mit Komma. |
| `crates/tools/src/option_check.rs` | Test kennt die Angaben der Schnitt-Werkzeuge, die nur gelesen werden. |
| `crates/ui-egui/src/shortcuts.rs` | Zifferntasten lösen keine Befehle des Foto-Fensters mehr aus, das es hier nicht gibt. Enter und Esc melden unten keinen unbekannten Befehl mehr. |
| `ASSETS.md` | Die Herkunft der eigenen Symbole. |
| `crates/ui-egui/src/i18n/de.tsv` | Ihre deutschen Texte. |
| `crates/mcp/src/ui_catalog.rs` | Wird mit `cargo xtask ui-commands` erzeugt. |
| `crates/ui-egui/src/state.rs` | Merkt sich die Ordner und Dateien des Fensters „Makro“ bei den Einstellungen, auch die gewählte Maßdatei je Grundschnitt. |
| `crates/ui-egui/src/dialogs/host.rs` | Bedient das Fenster „Makro“ zwischen den Bildern. |
| `crates/engine/src/prefs.rs`, `cmd.rs` | Merkt sich die Linien-Profile bei den Einstellungen, damit sie in jedem Dokument gelten. |
| `crates/ui-egui/src/menus/context.rs`, `menus/tree.rs`, `menus/state.rs`, `menus/labels.rs`, `menus/invoke.rs`, `menus/run.rs`, `menus/ui_commands.rs`, `palette.rs` | Das Untermenü „Linien-Profil“ im Rechtsklick-Menü und im Menü „Schnitt“, mit Haken am Profil der Auswahl. |
| `crates/ui-egui/src/dialogs/preset_manager.rs`, `dialogs/pdf_presets.rs`, `dialogs/print_presets.rs`, `dialogs/flattener_presets.rs`, `dialogs.rs` | „Profile verwalten …“ nutzt die Vorgaben-Liste des Originals; neu ist dort der Knopf „Zurücksetzen“. |
| `crates/ui-egui/src/shortcut_editor.rs`, `menus/tests.rs` | „Teile auslegen“ steht nur einmal in den Tastenkürzeln. Tests an den neuen Namen und den neuen ersten Reiter angepasst. |
| `crates/ui-egui/src/panel_docking/native_tests.rs`, `tests/selectall.rs`, `tests/scrub.rs`, `tests/type_keys.rs`, `tests/numfields.rs`, `tests/dimension_extension_properties.rs`, `tests/menu_access_keys.rs`, `panels/properties/tests.rs`, `panels/tests_selected_text.rs` | Tests an den neuen ersten Reiter und das neue Menü angepasst. |
| `crates/ui-egui/src/edit_toolbar/tests.rs` | Test kennt die Schnitt-Werkzeuge in der Liste aller Werkzeuge. |
| `crates/ui-egui/src/panels/learn/catalog.rs` | Überschrift ohne den Namen des Originals. |

## Die drei Bereiche: Entwurf, Schnittmuster, Layout

Welche Werkzeuge ein Bereich zeigt, steht in der eigenen Datei `crates/ui-egui/src/schnitt/areas.rs`.
Die Arbeitsbereiche des Originals sind nicht gelöscht. Sie stehen nur nicht mehr in der Auswahl.

| Datei | Was und warum |
|---|---|
| `crates/ui-egui/src/workspaces.rs` | Der Umschalter oben rechts und das Menü zeigen die drei Bereiche und eigene Arbeitsbereiche. Alte Einstellungen öffnen im Entwurf. |
| `crates/ui-egui/src/toolbar.rs`, `edit_toolbar.rs` | Jeder Bereich hat seine eigene Werkzeugleiste, auch mit Knöpfen für Befehle. |
| `crates/ui-egui/src/panel_docking.rs`, `state.rs` | Rechts stehen nur „Schnitt“, „Eigenschaften“ und „Ebenen“, im Bereich Schnittmuster dazu die „Schritte“. |
| `crates/ui-egui/src/app/view.rs`, `prefs_dialog/model.rs` | Drehen mit zwei Fingern auf dem Trackpad dreht die Fläche nicht mehr. |
| `crates/ui-egui/src/dialogs/new_document.rs`, `canvas/home.rs` | Papiergrößen A0 bis A4 in cm statt der Vorlagen für Web, Handy und Druck; Startseite ohne Lernkarten (sie stehen in der Hilfe). |
| `crates/ui-egui/src/panels/artboards.rs`, `canvas/artboards.rs`, `chrome/status_bar.rs`, `panels/layers/model.rs` | „Artboard 1“ und „Layer 1“ erscheinen als „Zeichenfläche 1“ und „Ebene 1“. In der Datei bleibt der englische Name. |

## Direkt am Grundschnitt arbeiten

Die eigenen Teile sind `crates/schnitt-kern/src/draft.rs`, `crates/tools/src/schnitt/draft.rs`,
`crates/engine/src/cmd/schnitt/take.rs` und `crates/ui-egui/src/schnitt/draft.rs`.

| Datei | Was und warum |
|---|---|
| `crates/ui-egui/src/canvas/tool_adapter.rs` | Vor dem Drücken auf einen losen Entwurf holt das Programm die Teile; beim Darüberfahren zeigt es ihren Umriss. |
| `crates/ui-egui/src/canvas.rs`, `caches.rs`, `app.rs` | Die Ansicht geht im selben Moment zur Kopie, damit die Maus an derselben Stelle bleibt. |
| `crates/engine/src/cmd/object/arrange.rs` | „Alles einblenden“ lässt die Umrisse verborgen, die ein eingefügter Grundschnitt für seine Teile mitführt. |

## Rechte Maustaste in den Schnitt-Werkzeugen

| Datei | Was und warum |
|---|---|
| `crates/tools/src/lib.rs`, `crates/engine/src/tooling.rs` | Ein Werkzeug kann den Klick mit der rechten Maustaste selbst nehmen (`Tool::secondary`, `Session::tool_secondary`). |
| `crates/ui-egui/src/canvas/context_menu.rs` | Nimmt das Werkzeug den Klick, öffnet sich das Menü der Zeichenfläche nicht. |
| `crates/tools/src/lib.rs`, `crates/ui-egui/src/canvas/overlays.rs` | Ein Werkzeug kann eine Fläche einfärben (`Overlay::Tint`): „Rauskopieren“ zeigt so das Teil, das entsteht. |
| `crates/tools/src/settings.rs`, `option_check.rs`, `catalog.rs`, `crates/ui-egui/src/chrome/hints.rs` | „Rauskopieren“ merkt sich, wie ausgewählt wird; neue Beschreibung und neue Hinweise. |

## Eckpunkte und Kurvenpunkte

Die eigenen Teile sind `crates/schnitt-kern/src/points.rs`, `crates/tools/src/schnitt/{points,point,curve,arrow}.rs`,
`crates/engine/src/cmd/schnitt/points.rs` und `crates/ui-egui/src/schnitt/points.rs`. Ein Pfad mit der Notiz
`schnitt-punkte` sagt über die Art seiner Ankerpunkte, welche die Linie teilen.

| Datei | Was und warum |
|---|---|
| `crates/tools/src/direct.rs` | Der weiße Pfeil lässt in solchen Pfaden die Kurvenpunkte aus und nimmt eine Kurve von Eckpunkt zu Eckpunkt. Andere Pfade verhalten sich wie im Original. |
| `crates/ui-egui/src/canvas/selection.rs` | Die ausgelassenen Punkte werden nicht gezeichnet. |

## Rechtsklick-Menü auf Deutsch

| Datei | Was und warum |
|---|---|
| `crates/ui-egui/src/canvas/context_menu.rs` | Merkt sich die Linie unter der Maus, damit ein Linien-Profil nur ihr gegeben wird. Mit dem weißen Pfeil wählt der Rechtsklick in einem Schnitt die einzelne Linie aus, nicht die ganze Gruppe. |
| `crates/ui-egui/src/menus/context.rs` | Die Namen der Untermenüs im Rechtsklick-Menü blieben im Original immer englisch. Sie werden jetzt übersetzt wie in der Menüleiste. |

## Die Funktionen aus den Schnittbüchern

Alle Funktionen haben dieselbe Form: was angeklickt wird, welche Maße es gibt, was entsteht. Die eigenen
Teile sind `crates/schnitt-kern/src/book.rs` mit dem Ordner `book/`, `crates/tools/src/schnitt/book.rs`,
`crates/engine/src/cmd/schnitt/{book,cloth}.rs` und `crates/ui-egui/src/schnitt/{book,cloth}.rs`. Eine neue
Funktion braucht nur einen Eintrag im Ordner `book/` und ihre deutschen Texte. Die Liste steht in
`docs/schnitt-funktionen.md`.

| Datei | Was und warum |
|---|---|
| `crates/ui-egui/src/menus/tree.rs` | Ein eigenes Menü „Funktionen“ neben „Schnitt“. |
| `crates/tools/src/catalog.rs`, `option_check.rs` | Beschreibungen und Prüfung der Werte für die fünfzehn neuen Werkzeuge. |
| `crates/ui-egui/src/icon_data.rs`, `ASSETS.md` | Die Symbole der vier Werkzeuge „Form und Länge“, „Blusen und Tops“, „Jacken, Westen und Hemden“ und „Passform“. |
| `crates/engine/src/tooling.rs`, `crates/mcp/src/headless.rs`, `crates/ui-egui/src/canvas/tool_adapter.rs` | Ein Werkzeug kann die Ansicht zu dem führen, was es gezeichnet hat (`UiRequest::Reveal`). |
| `crates/ui-egui/src/shortcuts.rs` | Cmd+A wählt nicht mehr alles aus, solange ein Maßfeld auf der Zeichenfläche offen ist. |
| `crates/ui-egui/src/canvas/tool_adapter.rs` | Auch ein Klick mit einem Schnitt-Werkzeug macht die Zeichenfläche unter dem Zeiger zur aktiven. |
| `crates/engine/src/tooling.rs`, `session/documents.rs` | Eine Meldung des Werkzeugs verschwindet nach Rückgängig und beim Wechsel in ein anderes Dokument. |
| `crates/ui-egui/src/menus/tests.rs` | Test an das neue Menü angepasst. |

## Schritte statt Zeichenflächen im Programmkern

Jede Änderung an einem Schnittteil wird ein Schritt, der Stand davor bleibt stehen. Die eigenen Teile sind
`crates/tools/src/schnitt/steps.rs`, `crates/engine/src/cmd/schnitt/{steps,steps/follow,finished,mappe}.rs`,
`crates/engine/src/session/pattern_steps.rs` und `crates/schnitt-kern/src/{change,booklet}.rs`.

| Datei | Was und warum |
|---|---|
| `crates/doc/src/artboard.rs`, `document.rs`, `lib.rs` | Eine Zeichenfläche hat eine Rolle (`BoardRole`): Seite wie bisher, Schritt mit Farbe oder Blatt aus dem Auslegen. Ohne Schritte steht in der Datei nichts Neues. |
| `crates/doc/src/node/ops.rs`, `node.rs` | Die alte Form unter einem geänderten Teil zählt nicht zu seiner Größe. |
| `crates/engine/src/session/{edit,execute,documents}.rs`, `session.rs`, `prefs.rs`, `lib.rs` | Nach jeder Änderung schaut das Programm, ob ein Teil anders ist, und legt den Schritt im selben Rückgängig-Schritt an. Beim Öffnen wird jede Seite eines älteren Schnitts ein Schritt. |
| `crates/engine/src/cmd/object/arrange.rs` | „Alles einblenden“ zeigt auch ausgeblendete Schritte wieder, die alten Formen bleiben verborgen. |
| `crates/tools/src/lib.rs` | Ein Werkzeug erfährt, dass seine Teile weitergerückt sind (`Tool::pieces_moved`). |
| `crates/pdf/src/print/layout.rs` | Gedruckt werden in einem Schnitt mit Schritten nur die ausgelegten Blätter. Gibt es keine, sagt das Programm, dass du erst auslegen musst. |
| `crates/svg/src/export/{nodes,paint}.rs`, `crates/eps/src/{ai_editing,legacy_ai}/writer.rs`, `crates/pdf` | Die alten Formen kommen in keine Datei. |
| `crates/cad`, `crates/eps/src/import`, `crates/pdf/src/import`, `crates/svg/src/import`, `crates/engine/src/cmd/{layer,menucmds,newdoc}.rs`, `cmd/fileio/*`, `font_export.rs` | Neue Zeichenflächen bekommen die Rolle „Seite“. |

## Schritte in der Oberfläche

Die eigenen Teile sind `crates/tools/src/schnitt/step.rs` (das Werkzeug) und
`crates/ui-egui/src/schnitt/{step,step_marks,steps_panel}.rs` (die Ansicht geht mit, Farben und Schilder, die Liste).
Schritte sieht und stellt man nur im Bereich Schnittmuster ein; neue Schritte entstehen trotzdem in jedem Bereich.

| Datei | Was und warum |
|---|---|
| `crates/ui-egui/src/state.rs` | Zeichenflächen sind normalerweise ausgeblendet. Die Einstellung heißt in der Datei jetzt `show_artboards`, damit ein früher gespeichertes „an“ nicht weiter gilt. |
| `crates/ui-egui/src/canvas/artboards.rs` | Ausgeblendete Zeichenflächen zeigen nur noch die Blätter aus dem Auslegen. Statt des Namens eines Schritts oder Blatts steht sein Schild, bei Schritten nur im Bereich Schnittmuster. |
| `crates/ui-egui/src/canvas/tool_adapter.rs`, `app/commands.rs` | Nach jeder Änderung geht die Ansicht mit dem Teil in den neuen Schritt, bei Rückgängig und Wiederholen auch. |
| `crates/ui-egui/src/app.rs`, `caches.rs` | Schritte sind im Fenster immer an, ihre Namen sind in der Sprache der Oberfläche. |
| `crates/ui-egui/src/panel_docking.rs`, `panels.rs` | Das Fenster „Schritte“ neben den Ebenen, nur im Bereich Schnittmuster und in eigenen Arbeitsbereichen, die von dort aus gespeichert wurden. Wer es woanders öffnet, kommt in den Bereich Schnittmuster. |
| `crates/ui-egui/src/workspaces.rs` | Gemerkte Anordnungen für Entwurf und Layout verlieren das Fenster „Schritte“, auch in eigenen Arbeitsbereichen, die von dort aus gespeichert wurden. |
| `crates/ui-egui/src/edit_toolbar.rs` | Hast du die Werkzeugleisten selbst geändert, ziehen „Schritte“ und „Neuer Schritt“ beim ersten Start vom Entwurf ins Schnittmuster um. |
| `crates/ui-egui/src/app/commands.rs`, `shortcuts/held_tool.rs` | Das Werkzeug „Schritte“ führt immer in den Bereich Schnittmuster, auch über ein Tastenkürzel. Es bleibt dann gewählt, wenn du die Taste loslässt. |
| `crates/ui-egui/src/menus/{model,run,state,ui_commands}.rs`, `crates/mcp/src/ui_catalog.rs` | Der Befehl „Schritte zeigen“ (Farben, Schilder und alte Formen zusammen) und der Menüpunkt „Liste der Schritte“, der in den Bereich Schnittmuster führt. |
| `crates/ui-egui/src/chrome/status_bar.rs` | Unten fehlt die Auswahl der Zeichenfläche, solange ein Schnitt in Schritten liegt und Zeichenflächen ausgeblendet sind. |

## Ein Fehler in der Geometrie-Bibliothek

Die Bibliothek `kurbo` (0.13.1, auch 0.13.2) rechnet ungenau, wo eine Gerade eine gleichmäßig
geformte Kurve kreuzt, deren Anfasser bei einem Drittel ihrer Länge sitzen. Alle Schnitt-Funktionen
nutzen deshalb eine eigene, geprüfte Berechnung (`crates/schnitt-kern/src/meet.rs`). Neue
Schnitt-Funktionen dürfen `intersect_line` und `winding` von `kurbo` nicht benutzen. Die Werkzeuge des
Originals, etwa Auswahl, Messer und Formerstellung, sind unverändert. Beim Anklicken einer Fläche mit
solchen Kurven gab in der Messung etwa einer von 250 Klicks die falsche Antwort.
