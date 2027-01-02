# Changelog

Alle belangrijke wijzigingen van JM-Orgue worden hier bijgehouden.
Format gebaseerd op [Keep a Changelog](https://keepachangelog.com/),
versies volgen [Semantic Versioning](https://semver.org/).

## [1.1.16] - 2027-01-02

### Orgelbouwer
- **Registers verplaats je nu in de Orgelbouwer zelf**, met slepen of met pijltjes. Dat is na opslaan ook de volgorde op het orgelscherm; een volgorde die je eerder bij Registersortering koos, neemt de Orgelbouwer bij het openen over. Een uitleg boven de klavieren laat ook zien dat je registers daar kunt hernoemen.

## [1.1.15] - 2026-12-31

### Orgelbouwer
- **Per bron kies je de zwelkast van de set of die van JM-Orgue.** Staan registers in de set in eigen rankzwelkasten, dan hield elke kast altijd een eigen trede. Met "Van JM-Orgue" volgen de registers van die bron nu de zwelkast van het klavier waarop je ze zet. Bestaande projecten blijven de kasten van de set gebruiken. Een project met de nieuwe keuze opent niet in versie 1.1.14 en ouder.

## [1.1.14] - 2026-12-31

### Instellingen
- **Waarschuwing bij het importeren van instellingen van een ander orgel.** De export noemt voortaan bij welk orgel hij hoort. Past een bestand niet bij het geladen orgel, dan vraagt de app eerst of je toch wilt importeren. Bij een bestand van een oudere versie vergelijkt de app de klavieren.

### Orgelbouwer
- **De Orgelbouwer spreekt alle zeven talen.** Knoppen, uitleg, controles, bronwindkleppen en de gewone aandachtspunten bij een bron volgen nu de gekozen taal. Alleen technische details over een windnetwerk dat niet overgenomen kan worden, en zeldzame foutmeldingen, blijven Nederlands. De handleidingen noemen de knoppen bij hun naam in de eigen taal.

## [1.1.13] - 2026-12-31

### Instellingen
- **Geïmporteerde instellingen gelden meteen en blijven staan.** De app speelde door met de oude volumes, galm, stemming en MIDI-koppelingen en zette die bij de volgende opslag weer over de import heen. Het orgel wordt nu direct opnieuw geladen met de geïmporteerde waarden. Van de vorige instellingen komt eerst een reservekopie in de gegevensmap van de app. Kent een ouder bestand een vinkje per orgel nog niet, dan blijft dat zoals het stond.
- **De registervolgorde en onbekende stemmingen komen mee.** Een volgorde die al op deze pc stond, hield de geïmporteerde tegen. Een eigen stemming van een andere pc klonk wel, maar stond niet in de keuzelijst.
- **De export bevat altijd de stand van nu,** met alle setzergeheugens, ook als er na een wijziging nog niets was opgeslagen.
- **Een onbruikbaar bestand geeft een melding.** Eerder gebeurde er bij een mislukte import of export zichtbaar niets.

## [1.1.12] - 2026-12-31

### Bediening
- **Regelaar inleren voor luisterpositie of bijgeluiden legt MIDI niet meer stil.** Zodra de regelaar was herkend, reageerde de app op geen enkele toets of knop meer tot je hem opnieuw startte. De koppeling wordt nu ook meteen bewaard, en de knop springt terug als je dezelfde regelaar opnieuw inleert.
- **Kanaal inleren bij Noteren zet de vensters niet meer stil.** Je kunt gewoon doorwerken tot je een toets speelt; nog een klik op de knop annuleert.
- **Annuleren bij klavier inleren werkt meteen.** De app bleef daarna nog tot twintig seconden op een toets wachten; wat je in die tijd speelde, klonk niet. Dat geldt ook voor het stoppen met inleren van de terugkoppeling.

### Instellingen
- **Alle acht setzergeheugens worden bij het orgel bewaard.** Alleen geheugen 1 zat in de orgelinstellingen en dus in de export. De andere stonden alleen in de browseropslag van de app. Na het importeren van instellingen blijven de geïmporteerde combinaties nu ook staan.
- **Galm, stemming en toonhoogte lopen gelijk op alle schermen.** Een ander scherm toonde de oude keuze en kon die weer terugzetten. Een nieuwe eigen stemming staat nu ook meteen in de keuzelijst.
- **Galm, stemming en toonhoogte worden meteen bewaard,** niet pas bij het afsluiten of wisselen van orgel.

## [1.1.11] - 2026-12-30

### Bediening
- **Setzerbalk inleren op het tabblad Knoppen inleren.** De cijfers 0–9 staan nu in dezelfde lijst als SET, +1, −1 en de geheugenniveaus. Druk je daarna op een ingeleerde knop, dan licht de regel op.
- **Inleren van consoleknoppen reageert weer.** Het venster stond tijdens het wachten stil, zodat er niets te zien was, en knoppen via Bluetooth werden niet gehoord. Nu zie je de aanwijzing, of het gelukt is, en kun je annuleren. Dezelfde knop twee keer inleren voert de actie niet meer dubbel uit.
- **Setzernummer gelijk op alle schermen.** Nummer, geheugenniveau en SET lopen op extra schermen mee met het hoofdscherm, en andersom. Op een smal scherm blijft het nummer in beeld. Ga je naar de instellingen en terug, dan staat het nummer er nog.

### Handleiding
- De handleiding beschrijft het inleren van de setzerknoppen in alle zeven talen.

## [1.1.10] - 2026-12-29

### Klank
- **De motor volgt de regelaar omlaag.** Zette je het motorvolume tijdens het spelen op nul, dan bleef de draaiende motor hoorbaar. Bij een heel lage stand duurde het lang voor hij zachter werd. Nu dooft hij in een fractie van een seconde uit naar de gekozen stand.
- **Schakelgeluiden van koppels en tremulant.** Koppelt een set opnamen van het in- en uitschakelen aan een koppel of tremulant, dan hoor je die nu bij het bedienen. Het volume volgt de regelaar Registers. Voor een nieuw orgel staat dit aan; per orgel om te zetten bij het gedrag van de set.
- **Ruimtelijke galm van de set (proef, standaard uit).** Levert een set een vierkanaals ruimteopname met de bijbehorende routes, dan kan de galm daaruit komen, met een eigen niveau en looptijd per klavier. De regelaar Nagalm bepaalt hoeveel je hoort. Het is een benadering; zet het per orgel aan bij het gedrag van de set.
- **Geen hapering bij galm naar 0%.** Bij een lange impulsrespons kostte het wissen van de galm een paar milliseconden, genoeg voor een tik bij een kleine buffer. Dat gaat nu vrijwel zonder rekentijd; de klank is gelijk.

### Bediening
- **Op en neer vegen op je eigen speeltafel.** Past het bord uit de Consolebouwer in zijn geheel op het scherm, dan zet je met een vinger nu ook registers die onder elkaar staan in één beweging om. Moet je schuiven om alles te zien, dan blijft op en neer schuiven en zijwaarts vegen.

### Handleiding
- De handleiding beschrijft in alle zeven talen de schakelgeluiden, de ruimtelijke galm van de set en het op en neer vegen.

### Onder de motorkap
- Svelte 5.63 en `thiserror` 2.0.24. Bij elke push controleert de bouwstraat nu ook of de Tauri-onderdelen in de interface en in de app dezelfde versie hebben; een verschil viel eerder pas op bij het bouwen van een uitgave.

## [1.1.9] - 2026-12-24

### Bediening
- **Vegen op je eigen speeltafel.** In een eigen indeling uit de Consolebouwer zet je registers, koppels, de tremulant en de effectknoppen nu ook vegend aan of uit, met de muis of zijwaarts met je vinger. Dat werkte alleen in de standaardindeling. In de ontwerper en het voorbeeld verandert niets.
- **Registermechaniek op je eigen speeltafel.** Heeft een set opnamen van de registermechaniek, dan klinken die nu ook als je in een eigen indeling op een register klikt.

### Handleiding
- De handleiding vermeldt in alle zeven talen dat vegen ook op een eigen speeltafel werkt.

### Onder de motorkap
- De integratieproef voor CODM-orgels volgt het gedrag sinds 0.9.49: pistons uit de set krijgen geen eigen knop en staan alleen in het importverslag. De proef verwachtte ze nog wel en meldde daardoor een fout; aan de app verandert niets.
- Twee onderdelen bijgewerkt: `thiserror` 2 en de uploadactie voor de installatiebestanden (3.1.0).
- Tauri 2.13 met de bijbehorende dialoog-, herstart- en updateonderdelen, en een reeks kleinere bibliotheken bijgewerkt. Klank en bediening blijven gelijk. Zelf bouwen vraagt nu Rust 1.94 of nieuwer.

## [1.1.8] - 2026-12-24

### Klank
- **Natuurlijke uitklank bij korte noten.** Bij staccato viel de galm in de opnamen soms ineens weg, en noten van bijna dezelfde lengte konden verschillend uitklinken. Nu klinkt de galm na een korte noot zachter, maar sterft hij even rustig uit als na een lange, zoals in een echte ruimte. Bij heel veel klinkende staarten maakt voortaan de zachtste plaats in plaats van de oudste. Nagalm inkorten dooft in deze stand gelijkmatig uit, zonder hoorbaar einde. Per orgel in te stellen onder Orgel-instellingen → Klank, bij Nagalm, en meteen te horen. Nieuwe orgels beginnen met de instelling aan; een orgel met opgeslagen instellingen klinkt zoals het klonk tot je hem aanzet.

### Orgelbouwer
- **Galm per bron.** Bij elke bron kies je wat er met de opgenomen galm gebeurt: behouden, inkorten (0,3 tot 8 seconden) of zo droog mogelijk. Dat werkt op de galm na het loslaten van een toets; de ruimte die tijdens het aanhouden meeklinkt, zit in de toon zelf en blijft. Bestaande projecten klinken als voorheen.
- **Eén galm over het hele orgel.** Kies in de Orgelbouwer een impulsrespons (WAV) en de sterkte. De keuze staat in het projectbestand en geldt na Opslaan en laden. Regel je de galm daarna bij onder Klank, dan blijft dat staan tot je de ruimte in de Orgelbouwer wijzigt. Een project met een van beide keuzes opent niet in oudere versies.

### Bediening
- **De tremulant veegt mee.** Veeg je over de registers, dan gaat de tremulantknop mee aan of uit, net als de koppels. Ook de effectknoppen gaan mee; die reageerden niet op vegen.

## [1.1.7] - 2026-12-23

### Bediening
- **Koppels werken als registers.** Je veegt ze met muis of vinger aan en uit, ook samen met registers, en met Shift+slepen zet je ze binnen hun klavier op een andere plek. Dat geldt in de koppelbalk en tussen de registers. Op een aanraakscherm verplaats je ze via Instellingen, Registersortering. De volgorde wordt per orgel bewaard en geldt ook op de tablet. Zonder eigen volgorde blijft alles staan zoals het stond.
- **MIDI-registers werken overal.** Registers, koppels en pistons die je via MIDI bedient, reageren ook als het Orgel-tabblad niet open is, bijvoorbeeld tijdens de instelwizard. Presets en SET werken alleen met de setzerbalk in beeld.

### Geheugen
- **Laden in twee stappen (instelling, standaard uit).** Bij een aanslag leest JM-Orgue eerst een extra seconde van elke opname en pas daarna de rest. Grote akkoorden zijn zo eerder veilig geladen, en de startbuffer kan van 2 naar 1 seconde: ongeveer de helft van het geheugen na het laden. Aanzetten kort een langere startbuffer in tot 1 seconde, na herladen van het orgel. De klank blijft gelijk; gecomprimeerde samples laden zoals voorheen.

### Opname
- **Opnemen als WAV.** Naast de opnameknop wissel je tussen MP3 en WAV. WAV is 24-bit stereo zonder verlies, in de samplerate van de uitgang. De keuze wordt onthouden.

### Klank
- **Galm in stereo.** Een impulsrespons met twee kanalen geeft een eigen galm voor links en rechts; de ruimte klinkt daardoor breder. Per orgel in te stellen bij Gedrag van de set; voor een orgel met opgeslagen instellingen staat het uit. Een mono impulsrespons klinkt als voorheen.

### Orgelbouwer
- **Eigen windwerk ook bij kleine balgen.** Sommige gecomprimeerde sets laten hun balgen na het vullen zo lang wachten dat de windladen stilvallen; zo'n bron speelde met het gewone windmodel. JM-Orgue laat de balgen dan meteen leveren en gebruikt toch het windwerk van de set. Het staat in het importverslag. Sets die al met hun eigen windwerk speelden, veranderen niet.
- **Meteen op druk.** Een orgel met eigen windwerk begint met draaiende ventilator en gevulde balgen. Bij sommige sets klonk een toon de eerste seconden na het laden te zacht.
- **Paden in een project.** Paden in een opgeslagen project gebruiken overal hetzelfde scheidingsteken. Een project teruglezen gaf eerder een ander pad dan er was opgeslagen.

### Noteren
- **Zwart afdrukken.** Gekleurde stemmen staan alleen op het scherm in kleur; op papier en in de PDF zijn noten en stokken weer zwart.

### Onder de motorkap
- **Interface op Svelte 5 en Vite 6.** Aan de bediening verandert niets; alle schermen zijn vergeleken met de vorige versie. Zestien plekken die hun toestand niet zichtbaar meekregen zijn hersteld (onder meer het blok met zwelinstellingen na het aanvinken), en een nieuwe controle in de tests bewaakt dat.

### Handleiding
- De handleiding beschrijft in alle zeven talen de WAV-opname, de galm in stereo, MIDI zonder setzerbalk, het orgel dat meteen op druk begint, het laden in twee stappen en het vegen en verplaatsen van registers en koppels.

## [1.1.6] - 2026-12-22

### Orgelbouwer
- **Eigen windwerk van gecomprimeerde Hauptwerk-sets.** Een bron uit een gecomprimeerde set speelt nu met de balgen, laden, kleppen en regelaars van de set zelf. De balgen vullen en legen om de beurt, en de druk komt uit op de waarde die de set voor zijn pijpen noemt. Het orgel begint met gevulde balgen. Bestaande projecten met zo'n bron kunnen daardoor iets anders klinken.
- **Controle vooraf.** Bij het laden draait het windnetwerk eerst proef, in rust en bij vol spel. Komt een windlade niet op druk of valt ze weg, dan speelt die bron met het gewone windmodel, zoals voorheen. De reden staat in het importverslag. Een leesbare set wordt alleen in rust gecontroleerd en klinkt verder precies als eerst.
- **Twee regelaars combineren.** Koppelingen die twee regelaars optellen, aftrekken of vermenigvuldigen worden ondersteund, ook bij leesbare sets.

## [1.1.5] - 2026-12-22

### Orgelbouwer
- **Vangnet voor automatische windkleppen.** In een gecomprimeerde Hauptwerk-set is niet te lezen hoe een windklep automatisch bediend wordt. Heeft een bron zulke kleppen, dan speelt hij in de Orgelbouwer voortaan altijd met het gewone windmodel, ook als de set een beginstand noemt. Zo kan een klep die ten onrechte dicht blijft de toon niet meer laten wegvallen. De melding staat bij de aandachtspunten van de bron. Rechtstreeks geladen orgels veranderen niet.

### Bediening
- **Pistons en registerknoppen via MIDI reageren sneller.** Ze worden direct en op volgorde verwerkt. Ook bij een snelle reeks komt elke druk aan, en SET bewaart de werkelijke registratie.

### Betrouwbaarheid
- **Audiovoorkeuren gaan niet meer verloren.** Het programma bewaart bij elke wijziging een reservekopie en herstelt een beschadigd bestand daaruit bij het starten.

### Snelheid
- **Lichtere mengkern.** Stemmen met ontstemming of wind kosten minder rekentijd. De klank is bit voor bit gelijk.
- **Bladmuziek laadt pas bij openen.** Het hoofdscherm hoeft het notatiedeel niet meer vooraf te laden.

## [1.1.4] - 2026-12-11

### Orgelbouwer
- **Pizzicato-klank op een Hauptwerk-set hersteld.** In 1.1.3 kreeg een regelaar van een gecomprimeerde set die geen beginstand noemde de waarde 0. Windkleppen die door zo'n regelaar bediend worden bleven daardoor dicht: de windvoorraad liep leeg en de toon viel na de aanslag weg. Die 0 is vervallen. Ontbreekt de beginstand, dan gebruikt de Orgelbouwer het eigen windnetwerk van de bron niet en spelen de registers met het gewone windmodel.

## [1.1.3] - 2026-12-07

### Orgelbouwer
- **Sets met een tremulant-golfvorm als bron.** Een Hauptwerk-set die zijn tremulant met een opgenomen golfvorm aanstuurt, werd als bron in zijn geheel geweigerd. Zo'n set is nu gewoon te gebruiken. De golfvorm zelf wordt niet overgenomen: het samengestelde orgel gebruikt zijn eigen tremulant per werk, en dat staat bij de aandachtspunten van de bron.
- **Windkleppen van gecomprimeerde sets.** Bij een gecomprimeerde Hauptwerk-definitie werd niet gelezen welke schakelaar of regelaar een windklep bedient, waardoor elke bediende klep als onvolledig werd gemeld. Die gegevens worden nu gelezen, en een regelaar zonder uitdrukkelijke beginstand krijgt de Hauptwerk-standaard 0.
- **Leesbare aandachtspunten.** Windmeldingen van een bron staan per oorzaak op één regel, met het aantal kleppen en een paar namen als voorbeeld. Een set met veel kleppen gaf eerder tientallen bijna gelijke regels.

### Import
- **Duidelijke melding bij ontbrekende samples.** Een Hauptwerk-set waarvan de samplepakketten leeg of onvolledig zijn, gaf de melding dat de indeling niet werd herkend. De melding zegt nu hoeveel registers de definitie beschrijft, dat de samples niet zijn gevonden en in welke map ze horen te staan.

## [1.1.2] - 2026-12-07

### Orgelbouwer
- **Hauptwerk-XML als bron.** De Orgelbouwer neemt ook gewone `.xml`-bestanden van Hauptwerk aan en herkent zelf of het een klassieke definitie of een Custom Organ is. De grens van 64 MiB voor een brondefinitie is vervallen; bij zeer grote sets blijft het beschikbare geheugen de grens.
- **Pakketmap per bron.** Een eerder gekozen pakketmap van een orgeldefinitie wordt per bron teruggevonden en met het project bewaard, ook bij oudere projecten zonder opgeslagen pakketmap. Een pakketmap die je in het project zelf kiest, gaat voor.
- **Custom Organ als bron.** Zo'n bron heeft geen oorspronkelijke pijptoonhoogtes en werkt met Automatisch gelijkstemmen; de andere stemkeuzes zijn voor die bron uitgeschakeld.
- **Bron met beveiligde samples.** Meldt een bron beveiligde samples die niet te lezen zijn, dan wordt niet meer de hele bron geweigerd: de leesbare registers blijven bruikbaar en de melding staat bij de aandachtspunten. Ontbrekende klankpakketten en een bron zonder speelbare registers blijven een fout.
- **Log opslaan.** Bij een foutmelding in de Orgelbouwer bewaar je met **Log opslaan…** een tekstbestand met de oorzaak, de versie, het bestand, de bestandsgrootte en de pakketmap. Het bestand bevat paden van je eigen computer.

## [1.1.1] - 2026-12-05

### Klank
- **Nagalm inkorten.** Onder Orgel-instellingen → Klank, bij Nagalm, bepaal je hoe lang een losgelaten toon nog naklinkt: van 0,2 tot 8 seconden. De galm die in de opnamen zelf zit, dooft dan binnen die tijd geleidelijk uit. Handig bij sets met een lange kerkgalm. De schuif werkt meteen en wordt per orgel bewaard. Standaard staat hij uit: elk orgel speelt zijn opnamen voluit, zoals voorheen.

## [1.1.0] - 2026-12-04

### Eigen koppels
- **Eigen koppel.** Onder Orgel-instellingen → Routing maak je zelf een koppel: je kiest op welk klavier je speelt, welk werk meeklinkt, op welke toonafstand en met welke speelwijze. De toonafstand is vrij, van −127 tot +127 halve tonen. Met **Speel twee toetsen** speel je de afstand in: de C gevolgd door de hogere G geeft een kwint omhoog (+7). Een toon die het doelwerk niet heeft, wordt overgeslagen.
- **Pizzicato.** Bij deze speelwijze geeft elke nieuwe aanslag één korte toon met de natuurlijke uitklank van de pijp, terwijl je eigen registers doorklinken. De pulsduur is instelbaar van 50 tot 250 ms en begint op 100 ms. Eerder loslaten kort de toon in. Een toets die je rechtstreeks op hetzelfde werk vasthoudt, blijft klinken.
- Een eigen koppel staat als gewone wipper tussen de koppels, ook in de stand Basis. Je kunt hem op een eigen console plaatsen, aan een MIDI-knop toewijzen en in een setzercombinatie opslaan; die toewijzingen blijven kloppen na hernoemen of het verwijderen van een ander koppel. De koppels worden per orgel bewaard. Bij een orgel uit de Orgelbouwer staan ze in het projectbestand en verhuizen ze mee.
- Bestaande koppels en bestaande orgels gedragen zich ongewijzigd.

## [1.0.0] - 2026-12-03

### Basis en Pro

- **Basis** biedt de speelbediening en de basisinstellingen. **Pro** geeft ook toegang tot de Orgelbouwer, Consolebouwer en uitgebreide instellingen. Houd de standknop drie seconden ingedrukt om te wisselen. JM-Orgue onthoudt de keuze voor alle orgels, ook na een herstart.
- Nieuwe gebruikers beginnen in Basis. Bestaande gebruikers beginnen in Pro en krijgen één keer uitleg over de standknop.
- Onder **Basisinstellingen → Uitgang per klavier** kies je per manuaal en voor het pedaal één uitgang of meerdere stereoparen. Beide standen gebruiken dezelfde toewijzingen. In de basisinstellingen kun je ook een testtoon afspelen en een MIDI-ingang, klavieren en zweltrede koppelen.
- Onder **Basisinstellingen → Hoofdtelefoon** kies je de uitgang van je hoofdtelefoon. Daarna wissel je met de knop in de balk bovenin tussen luidsprekers en hoofdtelefoon, ook in Basis.

### Talen

- Naast de taalkeuze in de bibliotheek en onderaan de website staat **Mis je jouw taal?**. De link opent een verzoek op GitHub, zodat duidelijk wordt welke talen gewenst zijn.

## [0.9.70] - 2026-11-28

### Consolebouwer
- **Intelligent uitlijnen.** Zet een paar bedieningen neer zoals je ze wilt hebben en kies ze met Shift+klik als voorbeeld. **Zet voort** plaatst de overige bedieningen van hetzelfde werk volgens jouw raster: dezelfde afstand, dezelfde regelafstand, hetzelfde afbreekpunt, een eventuele verspringing per rij, en dezelfde maat en vorm. **Maak netjes** schuift bedieningen die bijna op dat raster staan precies op hun plek. Je voorbeelden blijven staan, het blok stopt bij een ander werk, en na afloop kies je Behouden of Terugzetten.

### Orgelbouwer
- **Volume per sampleset.** Bij elke bron staat nu een veld Volume (dB), van −40 tot +20. Het geldt voor alle registers uit die sampleset.
- **Automatisch gelijkstemmen controleert de opnamen zelf.** Een sampleset waarvan de opnamen geen toonhoogtegegevens dragen, of gewoon de nominale noot vermelden terwijl het orgel hoger of lager staat, bleef in een samengesteld orgel op zijn eigen toonhoogte. De app meet nu per bron aan de opnamen hoeveel de werkelijke toon afwijkt en rekent dat mee. Bronnen waarvan de gegevens kloppen blijven ongewijzigd; gewone orgels ook. In het logboek staat per bron wat er gemeten is.

## [0.9.69] - 2026-11-28

### Eigen console op het orgelscherm
- **Het thema vult het hele scherm.** Kleur en textuur van je ontwerp lopen nu over het hele speelvlak door, niet alleen over het bord in het midden. De zwelschuif en overige onderdelen onder het bord volgen het thema.
- **Tremulanten zijn knoppen.** Een tremulant is nu een bediening in de Consolebouwer, in dezelfde vormen als registers en koppels, met MIDI-inleren. De automatische indeling zet hem bij de divisie waar de set een tremulant heeft; in "Beschikbare bediening" staat er een voor elke divisie. Een tremulant die niet op het ontwerp staat, blijft als losse knop onder het bord.
- **Werkenkeuze en Indeling zijn verborgen** zolang een eigen console actief is: het ontwerp bepaalt wat je ziet.
- **Schermkeuze in de werkbalk.** Heeft het ontwerp meer schermen, dan kies je links in de werkbalk welk scherm je ziet; de keuze wordt per venster bewaard.

## [0.9.68] - 2026-11-28

### Consolebouwer: treden in plaats van lepels
- De drie "lepels" uit 0.9.67 zijn vervangen door vier **treden**: een voettrede in de vorm van een pianopedaal die uit een sleuf steekt, met een naamplaatje erboven. Aan is ingetrapt en opzij in de inkeping gehaakt. Uitvoeringen: gesmeed ijzer, gepolijst messing (ovaal plaatje), ijzer met houten tredevlak en breed vernikkeld (messing naamplaatje). Samen nu achttien vormen.
- De knop heet nu "Koppels als treden onderin" en zet alle koppels van een scherm als treden in gecentreerde rijen onderaan. Een geselecteerde trede bepaalt de uitvoering; anders gesmeed ijzer.
- Een ontwerp dat in 0.9.67 met lepels is opgeslagen blijft leesbaar en tekent nu als de overeenkomstige trede; lepels zijn geen nieuwe keuze meer.
- Handleiding, website en de zeven talen zijn hierop aangepast.

## [0.9.67] - 2026-11-28

### Consolebouwer: lepels
- **Lepels als bediening**, zoals de voettreden (cuillères) van een Cavaillé-Coll-orgel: een porseleinen naamplaatje met een lepel eronder, in messing, zwart ijzer en hout. Aan is omlaag en opzij gehaakt. Samen nu zeventien vormen.
- **Koppels als lepels onderin.** Eén knop zet alle koppels van een scherm als lepels in gecentreerde rijen onderaan. Is een lepel geselecteerd, dan geldt die uitvoering; anders messing. Registers blijven staan.

### Orgelbouwer
- **Hauptwerk-definitie als bron.** Een bron waarvan het eigen windnetwerk niet (volledig) wordt ondersteund, liet het hele project weigeren; daardoor waren veel Hauptwerk-sets niet over te nemen. Nu laadt zo'n bron gewoon: zijn registers spelen met het gewone windmodel van JM-Orgue en het importverslag meldt waarom het bronwindnetwerk niet is gebruikt. Bronnen met een ondersteund netwerk houden dat. Sets in Hauptwerks gesloten opnameformaat blijven onleesbaar.
- **Meerdere registers tegelijk aan- of uitvinken:** naast "Kies zichtbare" staat "Wis zichtbare", en met Shift + klik zet je een hele reeks in één keer aan of uit.
- **Zwelkast gecontroleerd:** in een samengesteld orgel volgt de zwelstand de trede en verandert de klank mee, ook met een eigen console.

## [0.9.66] - 2026-11-28

### Consolebouwer: formaat voor alles, rijen uitlijnen, schermen, meer vormen en kleuren
- **Formaat voor alle bedieningen.** Naast "Alle bedieningen deze vorm" staat nu "Alle bedieningen dit formaat": de breedte en hoogte van de geselecteerde bediening gelden dan voor alle registers en koppels op alle schermen. Ronde vormen blijven rond.
- **Rijen en kolommen worden herkend.** Bedieningen die naast of onder elkaar staan vormen een rij of kolom. Sleep je een bediening ernaast, dan klikt die vast op dezelfde tussenruimte als de buren. Met "Rij uitlijnen" en "Kolom uitlijnen" zet je de herkende rij of kolom op één lijn met gelijke tussenruimte; het getal op de knop toont hoeveel bedieningen meedoen. Alt blijft vrij verplaatsen.
- **Schermen in plaats van pagina's.** Een ontwerp bestaat uit schermen. Elk extra venster ("Nieuw scherm") toont standaard zijn eigen scherm: het tweede venster het tweede scherm, enzovoort. De keuze per venster blijft bewaard; bestaande ontwerpen met pagina's blijven werken, hun pagina's heten nu schermen. De schermkiezer boven de speeltafel staat standaard uit en neemt dan geen ruimte in; met het vinkje "Schermkiezer tonen op het orgelscherm" zet je hem aan om binnen één venster te wisselen.
- **Zes nieuwe knopvormen:** ebbenhouten en palissander trekregister met ivoren inleg, ovale porseleinen plaat (harmonium en kabinetorgel), tongvormige registertoets, verlichte druktoets en vierkante houten trekker (barok). Samen nu veertien vormen.
- **Vier effen orgelkleuren** als afwerking: wijnrood, roomwit, orgelgroen en grijsblauw, naast notenhout, ivoor en donkere studio. Combineer ze met de textuur "Effen" voor een geschilderde kast, of met een textuur voor structuur.

### Orgelbouwer: gelijke toonhoogte en gemengde divisies
- **Automatisch gelijkstemmen** is het nieuwe standaardbeleid voor een bron. Elke pijp wordt op zijn gemeten toonhoogte bijgestemd naar de gezamenlijke concerttoonhoogte, zoals "Pijpen automatisch bijstemmen" bij een gewoon orgel; bewust zwevende stemmen houden hun zweving. Voorheen stond een nieuwe bron op "Concerttoonhoogte gelijkmaken" met 440 Hz als opgenomen A: zolang je de echte waarde niet invulde, veranderde er niets en klonken sets met een andere stemming onderling vals. De andere twee keuzes blijven bestaan en bestaande projecten houden hun instelling; zet een bron daar zo nodig zelf op "Automatisch gelijkstemmen".
- **Registers uit verschillende sets op één divisie.** Een project weigerde te laden zodra registers met een verschillende bronzwelkast of -tremulant op hetzelfde doelklavier stonden. Dat mag nu: de divisie heeft één zwelkast en één tremulant, en die gelden voor alle registers erop. Rankzwelkasten blijven per bron onafhankelijk.
- Een project met "Automatisch gelijkstemmen" opent niet in 0.9.65 of ouder.

## [0.9.65] - 2026-11-27

### Handleiding en website bijgewerkt
- De handleiding in zeven talen beschrijft nu ook de wijzigingen van 0.9.58 t/m 0.9.64: het hoofdvolume tot +20 dB, bijwerken van geïnstalleerde sets, galm die met een set meekomt, de positiebalk en het zelf toewijzen van kanalen bij MIDI afspelen, naar de opslaglocatie gaan na een opname, en voorbeelden van de Consolebouwer-stijlen. De PDF's zijn opnieuw gemaakt.
- De website (GitHub Pages) heeft een nieuwe sectie "Bouw je eigen speeltafel" met acht bedieningsvormen in verschillende afwerkingen en texturen, en vier nieuwe functiekaarten (Consolebouwer, Orgelbouwer, MIDI afspelen, sets bijwerken), in zeven talen.

## [0.9.64] - 2026-11-26

### Consolebouwer: echte ingebouwde texturen
- De zes ingebouwde texturen (fijne houtnerf, eikenhout, wortelnotenhout, ebbenhout, linnen, geborsteld metaal) bestaan niet meer uit streeppatronen maar uit echte, tegelbare structuren. Ze liggen als overlay over de themakleur, zodat notenhout, ivoor en donkere studio hun kleur houden. Houtnerf, eikenhout en ebbenhout zijn bewerkingen van CC0-houtfoto's (ambientCG); wortelnoot, linnen en geborsteld metaal zijn zelf gemaakt. Een eigen textuur blijft ongewijzigd.
- Bestaande ontwerpen behouden hun gekozen textuur, sterkte en grootte; alleen het uiterlijk van de ingebouwde texturen is rijker. De afbeeldingen (samen circa 420 KB) zitten in de app; `scripts/maak_consoletexturen.py` maakt ze opnieuw.

## [0.9.63] - 2026-11-26

### Handleidingen, vertalingen en projectpaden
- De handleiding in alle zeven talen beschrijft nu de Consolebouwer (F4) en de Orgelbouwer (F5) met bronwind; de PDF's zijn opnieuw gemaakt.
- De Consolebouwer-teksten in de app waren in het Duits, Frans, Italiaans, Spaans en Pools nog Engels; ze zijn vertaald (111 teksten per taal) met dezelfde termen als de tabbladen.
- Orgelbouwer: bij het opslaan van een `.jmorgan`-project blijven bronpaden relatief (en dus verhuisbaar) ook wanneer de projectmap als 8.3-kortenaam, symlink of subst-pad is opgegeven. Dit liet een test op de Windows-CI mislukken.

### Orgelbouwer — eerste versie
- Een project combineert nu **één tot 64 samplesets**. Begin met één bronkaart en voeg bronnen toe met **Bron toevoegen…**. Elke bron behoudt een eigen pakketmap, stemming en opnamepositie. Bronletters lopen na Z door als AA, AB, enzovoort; vanaf vijf bronnen gebruikt de registerkeuze een keuzelijst.
- Het projectformaat blijft versie 1. Bestaande projecten met twee bronnen openen zonder omzetting; hun bron-UUID's, registerdoelen en instellingen blijven behouden. De gezamenlijke grenzen blijven 2.048 registers, 16 gebruikte rankzwelkasten, 256 actieve windcompartimenten en 4.096 windcontrollers; meer bronnen vermenigvuldigen deze budgetten niet.
- Uitgebreid naar **2.048 registers**, maximaal 512 eigen koppels en 64 consolepagina's. MIDI-acties hebben een eigen brede adresruimte; ook register 2.048 en koppel 512 behouden een afzonderlijk doel. Oudere projectbindingen worden via hun blijvende doel-ID herleid.
- **Rankzwelkasten** uit JM-ACOUSTICS blijven behouden, ook bij leenpijpen en gekozen opnameposities. Kasten uit verschillende bronnen kunnen onafhankelijk op hetzelfde doelmanuaal worden bediend. Alleen daadwerkelijk gebruikte kasten tellen voor de grens van 16.
- **Bronwindnetwerken** behouden afzonderlijke compartimenten, balgen, verbindingen en pijpverbruik. De audiokern verwerkt hun druk per bronpijp, zodat bronnen op hetzelfde manuaal elkaar niet onbedoeld van wind voorzien.
- **Dynamische windkleppen** volgen binaire schakelaars en traploze bronregelaars, inclusief beginstand en omgekeerde schakelwerking. Bron-UUID en controllertype scheiden gelijke ID's. Een registerklep volgt zijn geselecteerde projectregisters: de bronschakelaar is ingeschakeld zolang minstens één gekoppeld register aanstaat. Zelfstandige kleppen zijn in de Orgelbouwer bedienbaar; hun waarden worden direct per project opgeslagen voordat de audiostand verandert.
- **Automatische bronregeling** omvat de complete afhankelijkheidsketen: balgextensie, druk en doorstroming als sensor, directe continue overdrachten, Willis-vertragingen, inertia, voorwaarden, schakelkoppelingen en richtinggevoelige drempelschakelaars. Mechanische balgen krijgen een begrensde positie en snelheid; gelijke bron-ID's blijven onafhankelijk. Automatische bedieningen en expliciet verborgen bronconstanten zijn alleen uitleesbaar; zelfstandige ingangen blijven instelbaar.
- Dit gebruikt het expliciete **JM-model**, zonder claim van identieke Hauptwerk-werking: continue waarden 0..127 met inversie, offset/factor en macht; Willis als exponentiële tijdconstante; inertia als gedempte veer. Handbediende kleppen gebruiken een overgang van 10 ms en onder 60% nominale bronlagedruk valt de klank geleidelijk weg. Onvolledige gegevens, onbekende schakelingen, zuiver directe continue lussen, `ContinuousControlDoubleLinkage`, balgveren en gedwongen balgstanden blokkeren laden vóór het actieve orgel wordt vervangen.
- Een geselecteerd register waarvan dezelfde bronschakelaar ook door bronautomatisering wordt aangestuurd, wordt vooraf geweigerd. De combinatie van die automatische bronlogica met projectregistratie heeft nog geen ondersteunde koppeling; de app wijzigt de projectregistratie daarvoor niet stilzwijgend.
- Nieuw tabblad **Orgelbouwer (F5)**, ook bereikbaar zonder geladen orgel. Kies registers uit één tot 64 leesbare samplesets, verdeel ze over eigen manualen/pedaal en bewaar een zelfstandig `.jmorgan`-project.
- Per bron oorspronkelijke stemming of normalisatie naar een gezamenlijke concerttoonhoogte, plus een eigen centcorrectie. Het interne temperament en bedoelde zwevingen blijven behouden; de globale temperamentkeuze wordt voor projecten vervangen door broninstellingen.
- Projectbestanden refereren aan de oorspronkelijke definities en audio. Validatie van bronnen en geselecteerde samples gebeurt vóór het vervangen van het actieve orgel; opslag gebruikt een tijdelijk bestand en een backup. Gewijzigde of ontbrekende bronnen worden gemeld.
- Blijvende projectregister-ID's verbinden de Orgelbouwer met consoleontwerpen en combinaties, ook bij herschikken of verplaatsen naar een ander manuaal. Ingeleerde MIDI-bedieningen worden via blijvende doelen herleid; verdwenen doelen worden niet aan een ander register gekoppeld. Projectinstellingen krijgen een eigen UUID-identiteit.
- Opgenomen galm blijft behouden. Aparte opgenomen tremulant-golfvormbesturing valt buiten deze versie. Verschillende gewone GO-windchestzwelkasten of tremulantgroepen vragen afzonderlijke doelmanualen; onafhankelijke JM-ACOUSTICS-rankkasten hebben die beperking niet.

### Visuele Consolebouwer
- Nieuw tabblad **Consolebouwer** voor het geladen orgel, bereikbaar met **F4** in het hoofdvenster. Plaats registers, koppels en eigen tekst op ontwerppagina's; gebruik een raster, magnetische uitlijnhulpen en formaatgrepen of stel positie en formaat in bij de eigenschappen. Houd Alt ingedrukt om vrij te verplaatsen.
- Acht bedieningsvormen: gewone, porseleinen of houten registerwippers, donkere of ivoren trekregisters, pistons met messingrand, gebogen theatertabs en vlakke knoppen. Elke fysieke variant heeft een eigen materiaalafwerking en duidelijke actieve stand.
- Kies een afwerking in notenhout, ivoor of een donkere studiostijl en een afzonderlijke textuur: houtnerf, eiken, wortelnoten, ebbenhout, linnen, geborsteld metaal, effen of een eigen afbeelding. Stel de textuursterkte en grootte in. Eigen PNG-, JPG- of WebP-afbeeldingen tot 2 MB en 8192 × 8192 pixels worden in het ontwerp opgenomen; er wordt geen computergebonden afbeeldingspad bewaard.
- De voorbeeldweergave laat het ontwerp zien zonder registers te bedienen; de speeltafel gebruikt na toepassen de bestaande register- en koppelacties.
- Ontwerpwijzigingen blijven tijdelijk tot **Toepassen**. Ongedaan maken en annuleren helpen bij het bewerken; de bestaande standaardconsole blijft beschikbaar door **Eigen console gebruiken** uit te zetten en toe te passen.
- Het ontwerp wordt veilig per orgeldefinitie bewaard, ook als meerdere definities in dezelfde map staan. Eerst wordt de lokale bibliotheek atomair opgeslagen, daarna de bijbehorende instellingen naast de definitie. Kan alleen de lokale opslag worden bijgewerkt, dan meldt de app dat. Ontbrekende of gewijzigde bedieningen kunnen in Consolebouwer worden hersteld.

## [0.9.62] - 2026-11-24

### Hangers bij registreren tijdens het afspelen van een MIDI-bestand
- Werkte je met het afspeel-keuzemenu (kanalen zelf aan klavieren toewijzen) en wisselde je tijdens het afspelen van
  registratie (register of koppel), dan kon een toon blijven hangen. Oorzaak: bij zo'n wissel plaatste de app de op dat
  moment klinkende noten opnieuw volgens de console-inleer, terwijl het afspelende bestand de afspeel-routering gebruikt.
  Door dat verschil kwam een noot op de verkeerde toon te staan en kreeg hij geen eindsignaal meer.
- Nu gebruikt de app bij een register- of koppelwissel dezelfde routering als waarmee de klinkende noten zijn geplaatst:
  de afspeel-routering zolang er een bestand speelt, anders de console-inleer. Daarmee blijft er niets meer hangen.

## [0.9.61] - 2026-11-24

### Galm: een met de set meegeleverde impulsrespons (IR)
- Een sampleset kan nu een eigen galm-IR meeleveren met een pad relatief t.o.v. de setmap. De app lost dat pad op
  tegen de map van de set, zodat de meegeleverde galm op elke computer werkt — ongeacht waar de set is geïnstalleerd.
  Voorheen werd het IR-pad altijd als absoluut pad gelezen, waardoor een meegeleverde IR niet werd gevonden. In het
  logboek staat nu of de set-IR geladen is of niet gevonden werd.

### Bibliotheek: update ook zichtbaar bij een handmatig geïnstalleerde set
- De "Update beschikbaar"-tegel verscheen alleen voor sets die de app zelf had gedownload (met bekende versie). Een set
  die met "map scannen" of handmatig was geïnstalleerd, kreeg geen tegel. Nu geldt: een geïnstalleerde set met een
  onbekende versie wordt als de oudste versie behandeld, zodat de update verschijnt zodra het manifest een hoger nummer
  heeft.

## [0.9.60] - 2026-11-24

### MIDI afspelen: twee kanalen naar hetzelfde klavier
- Wees je in het afspeel-keuzemenu twee kanalen van het bestand aan hetzelfde klavier toe, dan bleef het ene kanaal
  stil (de routering pakte per klavier alleen de eerste toewijzing). Nu kiest de routering per noot de toewijzing die
  bij het binnenkomende kanaal hoort, zodat beide kanalen op dat klavier klinken. Dit lost meteen op dat een noot die
  via zo'n kanaal startte geen eindsignaal kreeg en bleef hangen.

### MIDI afspelen: positiebalk om vooruit en terug te spoelen
- Bij een MIDI-bestand in de werkbalk verschijnt tijdens het spelen (en in pauze) een positiebalk naast de afspeelknop,
  met de speeltijd ernaast. Sleep de balk om vooruit of terug te spoelen; de speler zet op dat moment eerst alles stil,
  zodat er geen tonen blijven hangen bij het verspringen.

### Opname: naar de opslaglocatie gaan
- Na een MP3- of MIDI-opname vraagt het programma of je naar de opslaglocatie wilt. Bij "ja" opent de map met het
  opgeslagen bestand in de bestandsbeheerder, zodat je de opname meteen terugvindt.

## [0.9.59] - 2026-11-23

### Bibliotheek: een geïnstalleerde set die bijgewerkt kan worden
- Tot nu toe verdween een gedownloade set helemaal uit het aanbod zodra hij geïnstalleerd was, ook als er later een
  betere versie van kwam. Nu onthoudt de app met welke versie een set binnenkwam en vergelijkt die met het manifest:
  staat daar een hoger versienummer, dan verschijnt de set bovenaan het aanbod als groene tegel "Update beschikbaar".
- Bijwerken vervangt de set op dezelfde plek. De nieuwe versie wordt eerst náást de oude uitgepakt en pas daarna
  omgewisseld, zodat een mislukte of afgebroken download de oude set nooit beschadigt. De set die op dat moment geladen
  is wordt niet bijgewerkt (je kiest eerst een ander orgel). Teksten in zeven talen.

### Externe MIDI-bestanden: kanalen zelf toewijzen bij het afspelen
- Een gedownload MIDI-bestand gebruikt de kanaalindeling van zijn maker, die zelden klopt met hoe jouw orgel is
  ingeleerd. Daardoor kwamen de partijen op het verkeerde klavier of klonken ze niet. In het MIDI-menu staat nu, zodra
  er een bestand klaarstaat, het vinkje "Kanalen zelf toewijzen": per kanaal van het bestand kies je een klavier (of
  "niet laten klinken") en eventueel een octaafverschuiving (−2 tot +2).
- Dit geldt alléén tijdens het afspelen en laat je eigen console-inleer en je live spel ongemoeid. Standaard staat het
  uit: dan speelt een bestand zoals voorheen, volgens je inleer. Teksten in zeven talen.

### Aangehouden toon zwol regelmatig aan (lusnaad)
- Bij een aangehouden toon zwol de sterkte elke paar seconden hoorbaar aan en terug, bij alle orgels. Oorzaak: aan de
  naad van de klanklus mengde het programma altijd en lang (tot een halve seconde), met gewichten die bij nette
  luspunten optelden tot meer dan 1 — een bult van ongeveer +3 dB bij elke lusomloop.
- De menging is nu kort (10 ms) en de gewichten tellen samen op tot 1. Gemeten: de bult verdwijnt (van +3 naar +0,3 dB)
  en er komt geen tik bij. De klank is verder gelijk; de audio-kern doet aan de naad minder werk.

## [0.9.58] - 2026-11-21

### Hoofdvolume kan harder: tot +20 dB
- Het hoofdvolume liep tot +6 dB. Sommige sets geven zelf een laag niveau op en bleven daarmee te zacht. Het maximum is
  nu +20 dB: op de volumeknop, op de schuif onder Klank en op de afstandsbediening.
- Het volume wordt per orgel bewaard; een zachte set harder zetten verandert een andere set niet. Bestaande standen
  blijven zoals ze zijn. De begrenzer aan de uitgang voorkomt vervorming bij volle registraties.
- Gemeten in de app: van +6 naar +20 dB is de klank precies 14 dB sterker; een gevraagde waarde boven +20 wordt +20.

## [0.9.57] - 2026-11-18

### Handleiding bijgewerkt voor het korte octaaf, in zeven talen
- De regel over het korte octaaf beschrijft nu wat het doet: E, Fis en Gis klinken in de onderste octaaf als C, D en E,
  C, Cis, D en Dis doen daar niets, en het toetsbereik moet eerst zijn ingeleerd. Zeven PDF's opnieuw gemaakt.

### Pedaal krijgt de naam uit de set
- Het pedaal heette op het scherm altijd "Pedaal", wat de set ook opgaf. Nu staat er de naam uit de set (bijvoorbeeld
  "Pedal" of "Pédale"), net als bij de manualen; alleen een set zonder naam voor het pedaal houdt "Pedaal".
- Alleen de naam op het scherm verandert. De interne naam waaronder instellingen, MIDI-koppelingen en registraties zijn
  bewaard blijft gelijk, dus er gaat niets verloren.

### Kort octaaf hersteld
- Het vinkje **Kort octaaf** (per klavier, bij de MIDI-koppeling) deed niet wat het beloofde: het verschoof het hele klavier
  boven de onderste octaaf een grote terts, en de E-toets klonk bij geen enkele instelling als C. Nu werkt het zoals op een
  historisch orgel: in de onderste octaaf klinkt de E-toets als C, Fis als D en Gis als E; F, G, A, Bes en B klinken gewoon,
  en alles vanaf de c erboven blijft zoals het is.
- C, Cis, D en Dis van de onderste octaaf bestaan op het echte klavier niet en doen met het vinkje aan niets.
- De onderste octaaf begint bij de eerste E vanaf de laagste ingeleerde toets. Dat werkt voor een gewoon klavier dat op C
  begint en voor een echt kort-octaafklavier dat op de E-toets begint. Zonder ingeleerd toetsbereik doet het vinkje niets.
- Wie het vinkje aan had staan, krijgt het nieuwe gedrag; het oude was bij geen enkele instelling bruikbaar.
- Gemeten in de app op een set met een volledig onderste octaaf: E, Fis en Gis geven de pijpen van C, D en E, de overige
  toetsen hun eigen pijp, en de vier stille toetsen starten geen stem. De tooltip is in zeven talen bijgewerkt.
- Test-API: `/midi/mapping` kent het veld `short_octave`.

## [0.9.56] - 2026-11-13

### Handleiding bijgewerkt voor het MIDI-menu, in zeven talen
- Het pijltje naast de MIDI-knop, het openen van een MIDI-bestand en de afspeelknop staan in de werkbalktabel, met een verwijzing
  naar de speler onder Routing voor pauze, positie en tempo. Knopnamen uit de taalbestanden; zeven PDF's opnieuw gemaakt.

### MIDI-bestanden openen en afspelen vanuit de werkbalk
- Naast de MIDI-knop in de werkbalk staat een pijltje met een menu: **MIDI-bestand openen…** en **Opname starten/stoppen**.
  De MIDI-knop zelf neemt nog steeds op met één klik, zoals je gewend bent.
- Na het openen van een bestand (of na een opname) verschijnt een afspeelknop met de bestandsnaam in de tooltip. De knop wordt
  Stop zolang het bestand speelt en springt aan het eind zelf terug. Het bestand start pas als je op de knop drukt; trek zelf de
  registers, want een MIDI-bestand bevat alleen noten. Speelt er iets anders in de speler onder Routing, dan stopt de knop dat eerst.
- Tijdens het opnemen is Openen uitgeschakeld en staat er geen afspeelknop. Escape sluit het menu zonder naar de bibliotheek
  te springen; met een gesloten menu blijft Escape naar de bibliotheek gaan.

### Logboek legt uit waarom een set nog te downloaden lijkt
- Blijft een set uit het aanbod "Beschikbaar om te downloaden" staan, dan schrijft het programma één regel in het logboek:
  de namen waarmee de set is vergeleken, het aantal orgels in de bibliotheek, de plek van een eerdere download en de
  orgels die er het meest op lijken. Zo is te zien waarom het filter de set niet herkent, ook op een andere pc.
  De regel verschijnt pas als de bibliotheek geladen is en één keer per situatie. Er verandert niets aan het scherm.

## [0.9.55] - 2026-11-13

### Handleiding bijgewerkt voor het tabblad Laden en de oude instellingen, in zeven talen
- Beschreven: het nieuwe tabblad Laden in de orgelinstellingen, een eigen instellingenbestand per orgeldefinitie, de vraag bij
  een ouder instellingenbestand zonder bekende eigenaar (met Annuleren om later te beslissen) en het later overnemen
  via de orgelinstellingen. Knopnamen uit de taalbestanden; zeven PDF's opnieuw gemaakt. Het versienummer in de handleiding
  gaat mee bij de volgende release.

### Instellingen veiliger opgeslagen
- De bibliotheek met alle orgelinstellingen (`organ_library.json`) en de instellingenbestanden naast een orgel worden nu
  via een uniek tijdelijk bestand geschreven. Dit verkleint de kans op een afgekapt bestand bij een onderbroken opslag.
- Bij elke start maakt het programma een kopie van de goed gelezen bibliotheek (`organ_library.json.bak`). Is de bibliotheek
  toch onleesbaar, dan wordt hij bewaard als `organ_library.json.kapot` en gaat het programma verder met die kopie. Voorheen
  begon het dan met een lege bibliotheek en overschreef de eerste wijziging alle instellingen.
- De reservekopie wordt bij herstel direct teruggeschreven; het beschadigde bestand blijft bewaard.

### Instellingen voor orgels in dezelfde map
- Iedere orgeldefinitie krijgt een eigen instellingenbestand. Een samplemap krijgt ook een afzonderlijk bestand, zodat
  varianten in dezelfde map elkaars instellingen niet meer overschrijven of automatisch overnemen.
- Een ouder `.jm-settings.json` vermeldt niet bij welk orgel het hoort. Het bestand blijft bewaard en is na een
  expliciete keuze te importeren. De instellingen die al in de lokale bibliotheek staan blijven leidend.
- De keuze om later te beslissen wordt per orgel op deze pc onthouden, ook na een mislukte lading of herstart.
  Overnemen blijft beschikbaar via de knop in de orgelinstellingen.
- Na het overnemen voor het al geladen orgel ververst ook het instellingenscherm. Automatisch opslaan wacht totdat
  de nieuwe waarden in het scherm zijn hersteld; oude asynchrone antwoorden mogen een nieuwe lading niet terugdraaien.

### Nieuw orgel begint schoon
- Een orgel dat voor het eerst geladen wordt, nam de luisterpositie, het volume van de bijgeluiden, de toonhoogtecorrectie,
  automatisch bijstemmen, de toetsmechaniek, de uitgangen van de bijgeluiden, de MIDI-koppelingen voor luisterpositie en
  bijgeluiden en het doorlopend klavier over van het orgel dat ervoor geladen was. Nu krijgt het de standaardwaarden.
  Orgels die al instellingen hebben, veranderen niet.

### Instellingenscherm toont de audio-uitgang die werkelijk is opgeslagen
- Het instellingenscherm hield een eigen kopie bij van de gekozen driver, het apparaat, de buffer en de samplerate. Die kon
  afwijken van wat het programma bij de start gebruikt. Het scherm leest de keuze nu uit dezelfde plek als het programma
  zelf. Er verandert niets aan de uitgang waarop het orgel klinkt.

### Registervolgorde gaat mee met het orgel
- Een eigen registervolgorde stond al in de instellingen van het orgel, maar werd alleen door de afstandsbediening gelezen.
  Laad je een orgel dat op deze pc nog geen eigen volgorde heeft (een set met zijn instellingenbestand van een andere pc),
  dan wordt de volgorde uit die instellingen overgenomen. Een volgorde die je op deze pc hebt gemaakt, blijft zoals hij is.
  Ook een expliciet gekozen oorspronkelijke volgorde wordt bewaard. Oudere bestanden bevatten dit onderscheid nog niet.

### Tabblad Laden in de orgelinstellingen
- De blokken Opnameposities en Registers niet laden staan nu op een eigen tabblad Laden in plaats van onder Klank. Ze gaan
  over wat er van de set in het geheugen komt. Onder Alles staat alles nog bij elkaar.

### Intern
- De vlaggen voor het gedrag van de set staan in één lijst (`orgelvlaggen.rs`); een vlag toevoegen raakt nog drie plekken
  in plaats van elf, en de compiler wijst ze aan. Namen en standaardwaarden zijn gelijk gebleven.

## [0.9.54] - 2026-11-12

### Tremulant-golfvormen ook uit gecomprimeerde Hauptwerk-sets (C5)
- De opgenomen tremulant-golfvormen worden nu ook gelezen uit gecomprimeerde Hauptwerk-definities, de meeste commerciële
  sets. Per bestand wordt gecontroleerd of de verwijzingen kloppen (tremulant, sample, pijp); klopt iets niet, dan blijft
  de gewone sinus. Daarmee werkt het vinkje "Tremulant volgt de golfvorm van de set" ook bij deze sets.
- Geeft de set geen snelheid voor het aanstaande tremulant of geen diepte per pijp, dan geldt de snelheid bij uitgaan
  en de diepte van de golfvorm zelf. Heeft een werk verschillende golfvormen per pijpgroep, dan volgt het de meest
  gebruikte. Met het vinkje uit verandert er niets.

### Handleiding bijgewerkt naar 0.9.53, in zeven talen
- Het vinkje "Tremulant volgt de golfvorm van de set" staat in het blok Gedrag van de set, met uitleg; het importverslag
  zegt niet meer dat de golfvormen niet gebruikt worden. Zeven PDF's opnieuw gemaakt.

## [0.9.53] - 2026-11-12

### Tremulant volgt de opgenomen golfvorm van de set (C5, stap 2)
- Nieuw vinkje per orgel "Tremulant volgt de golfvorm van de set" (Instellingen → Klank). Bij een Hauptwerk-set met
  opgenomen tremulant-golfvormen krijgt de tremulant van een werk de vorm van die golfvorm (een gemeten cyclus van
  toonhoogte en sterkte) en de snelheid van de set, en elke pijp de diepte die de set voor haar opgeeft. De snelheid en
  diepte van de tremulantknoppen gelden dan niet. Registers met echte tremulant-opnamen veranderen niet.
- Standaard: bestaande orgels uit (geen verandering), nieuwe orgels aan. Uit = de gewone sinus, ongewijzigd.
- Gemeten in de app (leesbare set, één register, noot a''): met het vinkje 6,38 Hz, 5,3 cent en 3,4 % sterkte, zoals de
  set voorschrijft (6,4 Hz, ongeveer 5 cent, 3,5 %); zonder 5,98 Hz, 15 cent en 10,4 %, zoals voorheen.
- Alleen leesbare Hauptwerk-definities; de derde-harmonische-golfvorm (klankkleur) wordt nog niet gebruikt.
- Test-API: `/tremulant?…&lfo=1` zet ook de LFO-tremulant, zoals de knop in het orgelscherm.

### Handleiding bijgewerkt naar 0.9.52, in zeven talen
- Nieuw beschreven: de vinkjes "Windwerk van de set" en "Koppels van de set volledig inlezen", het windwerk in het importverslag,
  "Samples in het geheugen", de schijfcache en het advies voor de startbuffer met de knop Overnemen. De vermeldingen
  "vanaf versie 0.9.52" zijn weg. Knopnamen uit de taalbestanden; zeven PDF's opnieuw gemaakt, geen nieuwe schermafdrukken.

## [0.9.52] - 2026-11-12

### Motorgeluid en mechaniekgeluiden bij Hauptwerk-sets met eigen pallet-schakelaars
- Bij gecomprimeerde Hauptwerk-sets herkende de importer soms een veld met overal dezelfde waarde als pallet-schakelaar
  van de pijp. Daardoor werd in twee sets het motorgeluid niet gevonden. Zo'n veld telt nu niet meer mee (de windvelden
  van de pijp evenmin).
- Nieuw: toets- en registermechaniek van sets die elke klik als eigen pijp achter een schakelaar zetten (rangen als
  "DrawStop-On noise" en "Key-Off noise"). De klik wordt via het schakelnetwerk aan het register of aan de toets en het
  klavier gekoppeld; speelt een toets twee werken, dan hoort de klik bij de hoofddivisie van het klavier. Werkt met de
  bestaande instellingen voor registermechaniek en toetsmechaniek.
- Registers, pijpen en koppels van alle geteste sets blijven gelijk.

### Windwerk ook bij gecomprimeerde Hauptwerk-sets (D4, fase 3)
- Het windwerk (balgen, laden, kanalen, verbruik per pijp) wordt nu ook gelezen uit gecomprimeerde Hauptwerk-definities,
  de meeste commerciële sets. Per bestand wordt gecontroleerd of de gegevens kloppen (verwijzingen naar bestaande laden,
  balgen met oppervlak en gewicht, aannemelijk verbruik); klopt iets niet, dan wordt er niets gelezen. Daarmee werkt het
  vinkje "Windwerk van de set" ook bij deze sets. Met het vinkje uit verandert er niets.

### Windmodel volgt het windwerk van de set (D4, fase 1)
- Nieuw vinkje per orgel "Windwerk van de set" (onder Klank): bij een leesbare Hauptwerk-set die haar windwerk beschrijft,
  wordt elke balg van de set één windgroep (een set met één magazijn voor het hele orgel krijgt dus één groep), komt het
  luchtverbruik per pijp uit de set (per groep geschaald, zodat de diepte bij de knoppen blijft), en is de middenstand van
  balggrootte en maximale daling de waarde van die balg; de knoppen schalen die. Een balg met onaannemelijke gegevens houdt
  de standaard. Met het vinkje aan blijft de eigen opgeslagen indeling van de windgroepen bewaard voor als het weer uit gaat.
- Standaard: bestaande orgels uit (geen verandering), nieuwe orgels aan. Uit = het gewone windmodel, ongewijzigd.

### Windwerk van de set in het importverslag (D4, fase 0)
- Bij leesbare Hauptwerk-sets leest JM-Orgue nu het windwerk van de set: de balgen (afmetingen, massa, demping), de laden
  en kanalen ertussen, en per pijp de lade en het luchtverbruik. Het importverslag meldt per balg de eigenfrequentie, de
  druk en welke werken eraan hangen. De klank verandert hier nog niet; dit is de basis om het windmodel straks met de
  gegevens van de set te sturen.

### Koppels van Hauptwerk-sets volledig inlezen (E3)
- Bij een aantal Hauptwerk-sets toonde JM-Orgue geraden koppels (elk manuaal aan elk ander en aan het pedaal) in plaats van
  de koppels van de set. Twee oorzaken: koppels die naar een ander *klavier* wijzen werden overgeslagen, en als de set
  niet met een vaste route zei welk werk een klavier bespeelt, vielen alle koppels van dat klavier weg. Nu leest JM-Orgue
  ook die koppels, met octaafkoppels en koppels binnen één klavier; welk werk een klavier bespeelt haalt hij uit het
  schakelnetwerk van de set. Gemeten op vijf leesbare sets: in plaats van 19 tot 69 geraden koppels de 3 tot 17 van de set.
- Per orgel (vinkje "Koppels van de set volledig inlezen" onder Instellingen → Klank): een orgel dat al instellingen heeft
  houdt de koppels zoals ze waren; een nieuw orgel krijgt die van de set.
- Telprogramma `schakelnet_tellen`: geen knop van de speeltafel bedient in deze sets meer dan één register of koppel, dus
  een volledige simulatie van het schakelnetwerk is niet nodig.

### Audio-thread zonder locks (D1, fase 4)
- De audio-thread neemt geen locks meer: zijn eigen instellingen zijn gewone waarden, de piekmeters zijn atomair, en bij
  een opname of een wissel van audioapparaat wacht hij nooit (in het zeldzame geval dat iets bezet is, geeft dat ene blok
  stilte). Klank ongewijzigd (referentieproef binnen de meetruis).
- `/perf/slechtste`: `locks_ms` heet nu `deelsegmenten_ms` (alleen nog de deeltijden van het voorrekenen).

### Audio-thread zonder geheugenaanvragen en logregels (D1, fase 2 en 3)
- Tijdens het spelen, bij een registerwissel, een tremulantwissel en een lopende opname vraagt de audio-thread geen geheugen meer
  aan en schrijft hij geen logregels (gemeten met de teller: van tot 76 aanvragen per callback naar 0). Bij een orgelwissel ging
  het van ruim 1600 in één callback naar 1. Wat de audio-thread opgaf (oude kaarten, opnamebuffers), gaat naar een
  opruimthread.
- De regels in het logbestand blijven, maar komen nu van de kant die het commando verstuurt; meldingen tijdens het spelen
  ("geen opname voor deze pijp", "zwaar belast") schrijft een eigen thread.

### Orgelwissel in één keer (D1/F3, fase 0 en 1)
- Bij het wisselen van orgel gaat alles voor de klankmachine (opnamen, registerkaarten, tremulanten, intonatie, kasten, wind en
  de standaardwaarden) als één pakket naar de audio-thread, die het in één keer verwerkt. Een noot ziet daardoor het hele oude of
  het hele nieuwe orgel; tot nu toe kon een noot tijdens het laden de opnamen van het nieuwe orgel al met de registratie van het oude
  starten. Wordt het laden afgebroken, dan merkt de klankmachine niets en blijft het vorige orgel speelbaar.
- De lijst met beginstukken van de opnamen wordt bij de wissel niet meer stuk voor stuk overgenomen in de audio-thread, maar in één
  keer omgezet.
- Voor testbouw: met de feature `rt-toezicht` telt het programma de geheugenaanvragen in de audio-callback (`/perf/slechtste`,
  veld `allocaties`). Een gewone bouw verandert niet.

### Advies voor de startbuffer (C2, fase 3)
- Het programma houdt bij hoe lang het duurt voordat een volledige opname binnen is nadat een toets is aangeslagen (schijf, decoderen
  en wachtrij samen). Dat is precies de tijd die de startbuffer moet overbruggen. Na genoeg metingen (200 opnamen) staat onder de
  startbuffer in Instellingen → Audio uitvoer een advies: de kleinste keuze van minstens twee keer de tijd waarbinnen 98% van de
  opnamen binnen was, en een stap hoger als een startbuffer ooit op was. Met de knop **Overnemen** neem je het advies over; er wordt
  niets vanzelf veranderd. Gemeten op een snelle pc met een grote HW-set: 98% binnen 150 ms, advies 300 ms (standaard staat 2 s).

### Schijfcache van gedecodeerde samples (C2, fase 2)
- Opnamen die duur zijn om te maken (WavPack uitpakken, of omrekenen naar de samplerate van de uitgang, zoals bij 44,1 kHz-sets op een
  48 kHz-uitgang) worden na de eerste keer op schijf bewaard en daarna veel sneller geladen: gemeten gemiddeld ~9 ms in plaats van
  ~35 ms per volledige opname. Het schrijven gebeurt op een eigen thread; de lader wacht niet op de schijf. Gewone WAV-bestanden in de
  juiste samplerate worden niet gecachet.
- De klank is bit-identiek: het bestand bevat precies de gedecodeerde waarden (16- of 24-bit waar dat exact kan, anders 32-bit), met
  een controlesom; een beschadigd of verouderd bestand (andere bron, samplerate, looppunten of stereo-instelling) wordt genegeerd.
- Instellingen → Audio uitvoer: **Schijfcache van gedecodeerde samples** (standaard aan), **Maximum** (standaard 20 GB; daarboven gaan
  de langst niet gebruikte bestanden eerst weg), de grootte in gebruik en de knop **Cache legen**. De cache staat in de cachemap van het
  systeem (Windows: AppData\Local\nl.jm-orgue.app\samplecache).

### Samples in de bitdiepte van de bron, sneller laden (C2, fase 0 en 1)
- Samples die exact in 16 bit passen worden nu als 16 bit in het geheugen bewaard in plaats van als 32-bit getallen: half zoveel geheugen
  voor die sets. Bij het afspelen worden precies dezelfde waarden teruggelezen; de klank is bit voor bit gelijk (met test bewezen, via
  beide leesroutes, cubisch en lineair).
- Nieuwe keuze onder Instellingen → Audio uitvoer → **Opslag van samples**: 32-bit (zoals vroeger), 16-bit waar exact (standaard) of
  16- en 24-bit waar exact. 24-bit bespaart een kwart geheugen, maar kost merkbaar meer rekenwerk bij het mengen (gemeten ruim 60% per
  stem); daarom staat het niet standaard aan. Een wijziging geldt na het opnieuw laden van het orgel.
- Het programma gebruikt een andere geheugenbeheerder (mimalloc, MIT-licentie). Het laden van een groot orgel is daardoor veel sneller:
  gemeten 6,7 → 1,0 s voor een GO-set en 6,5–19 → 2,1 s voor een grote HW-set (bestanden in de systeemcache). Vrijgegeven geheugen gaat
  direct terug naar het systeem, ook na een orgelwissel.

### Handleiding bijgewerkt naar 0.9.51, in zeven talen
- De handleiding beschrijft nu ook wat sinds 0.9.49 is toegevoegd: pakketten en RAR-archieven openen (ook meerdelig), de tegels voor
  downloadbare sets, wat het importverslag over de set meldt, het blok "Gedrag van de set (dit orgel)" met de vinkjes per orgel en de
  zwelkast van de set, de knop "Van de set" bij de crescendo, en bij Audio uitvoer het basmanagement, het geheugenplafond dat het vrije
  geheugen volgt en de realtime-prioriteit. Wat pas na 0.9.51 komt (registers niet laden, het geheugen per keuze van de startbuffer en de
  tremulant-golfvormen in het verslag) staat erin met "vanaf versie 0.9.52".
- De namen van knoppen en tabbladen zijn per taal rechtstreeks uit de taalbestanden van het programma gehaald, dus ze kloppen letterlijk met
  het scherm. Er zijn geen nieuwe schermafdrukken gemaakt; de bestaande afbeeldingen zijn ongewijzigd. De zeven PDF's zijn opnieuw
  gemaakt (Chrome, headless). Bij de volgende versie hoort het versienummer op de titelpagina mee te gaan.

### Registers niet laden, per orgel (F2, deel 1)
- Onder Orgel-instellingen → Klank staat een nieuw blok **Registers niet laden**: een lijst van alle registers van het orgel, per divisie,
  met het geheugen dat elk register vooraf vraagt en bovenaan "Nu geladen / met deze keuze / alle registers". Vink af wat je niet gebruikt,
  kies **Toepassen en herladen**, en die registers worden bij het laden overgeslagen: dat scheelt geheugen en laadtijd. **Alles laden**
  zet alle vinkjes terug. De keuze wordt per orgel bewaard in de instellingen van dat orgel; een orgel zonder keuze laadt alles, dus
  bestaande orgels veranderen niet.
- De weggelaten registers worden uit de definitie gehaald voordat er iets van gemaakt wordt: de schatting van het geheugen, de laadroute, de
  knoppen en de rest zien gewoon een kleiner orgel. Het geheugen per register komt uit dezelfde telling als de schatting vooraf (unieke
  bestanden en segmenten, voor de aangezette opnameposities, bij de ingestelde startbuffer). Registers die bestanden delen tellen in de
  lijst elk mee, dus het totaal van de lijst is eerder te hoog dan te laag. Mechaniek en ruis staan niet in de lijst. Een samplemap kent
  geen lijst en laadt alles.
- Gemeten in de app op een demo-orgel: drie registers uitgezet gaf 16 knoppen worden 13, de schatting daalde van 2784 naar 2554 MB (precies
  de 229 MB die die drie samen kostten), en alles terugzetten gaf weer 16 registers en 2784 MB. Zes eenheidstests (`register_filter.rs`).
- Niet gedaan: rangen binnen één register weglaten, en registers die in opgeslagen registraties, crescendo-trappen of setzer-combinaties
  voorkomen krijgen geen waarschuwing. In de proef (twee aangetrokken registers die daarna werden weggelaten) gaf dat geen fouten in het logboek.

### Opgenomen tremulant-golfvormen van de set lezen en tonen (C5, stap 1)
- Veel Hauptwerk-sets beschrijven hun tremulant met opgenomen golfvormen: per tremulant twee bestanden (de golfvorm voor toonhoogte en
  grondtoon, en die voor de derde harmonische) en per pijp een diepte-aanpassing (amplitude in dB, toonhoogte in procent, en een filter
  bij de derde harmonische). Die gegevens worden nu ingelezen en per tremulant in het importverslag getoond: de twee bestanden, het aantal
  pijpen en de mediaan van de drie waarden. Bij een gecomprimeerde definitie, waarvan de velden niet te lezen zijn, meldt het verslag
  alleen het aantal golfvormen.
- Alleen informatie: **de klank is niet veranderd**. JM-Orgue past de golfvormen nog niet toe en geeft de tremulant zijn eenvoudige
  modulatie; het toepassen vraagt een luistertest en volgt als stap 2. Vier leesbare sets zijn getest (twee tot drie golfvormen en
  1257 tot 1716 pijpen per set); drie grote gecomprimeerde sets hebben er 268 tot 1315.
- Drie nieuwe tests en het voorbeeld `vpo-sampler/examples/golfvormen_tonen.rs`.

### Geheugen per keuze van de startbuffer tonen (F2, deel 3)
- Onder Algemene instellingen → Audio uitvoer staat achter elke keuze van de **Startbuffer per opname** nu het geheugen dat het geladen
  orgel dan vooraf vraagt, bijvoorbeeld "500 ms · 2,8 GB", met een regel uitleg eronder. Het getal komt uit dezelfde telling als de
  geheugenwaarschuwing en het plafond (unieke bestanden, alle aangezette opnameposities, ook lagen zonder positie); de grootte per
  buffer schaalt lineair met de tijd, met de bestaande ondergrens. Voor een samplemap of zonder geladen orgel wordt niets getoond.
- Alleen weergave: de startbuffer zelf, het laden en de klank zijn niet veranderd. Gemeten in de app: bij de ingestelde 500 ms is het
  getal gelijk aan de schatting in het logboek (2784 MB voor een demo-orgel).

## [0.9.51] - 2026-11-11

### RAR-pakketten (ook meerdelig) rechtstreeks openen (C6, stap 2)
- Bij "Orgel openen" kun je nu ook een `.rar`-archief kiezen. Het gaat zoals bij `.orgue`: eenmalig uitgepakt in de map `pakketten` van de
  app (tijdelijke map die bij succes hernoemd wordt, voortgang in de laadbalk, daarna hergebruikt), en de ondiepste orgeldefinitie wordt
  geladen (`.organ`, anders `.Organ_Hauptwerk_xml`). Een meerdelig archief (`naam.part1.rar`, `naam.part2.rar`, ...) wordt vanaf het
  eerste deel uitgepakt, ook als je een ander deel kiest; alle delen moeten in dezelfde map staan, anders volgt een duidelijke melding.
  Paden met `..`, een absoluut pad of een schijfletter in het archief worden overgeslagen. Een met wachtwoord beveiligd archief wordt
  met een eigen melding geweigerd (wachtwoorden worden niet ondersteund).
- Licentie: het uitpakken gebruikt de UnRAR-code van RARLAB via de Rust-bibliotheek `unrar` 0.5.8 (MIT of Apache-2.0). De UnRAR-licentie
  staat het gebruik in elke software toe om RAR-archieven te lezen, mits de licentietekst meegeleverd wordt en er geen RAR-archiver mee
  gemaakt wordt; wij pakken alleen uit. De tekst staat in `docs/LICENTIES_DERDEN.md`.
- Technisch: cargo-feature `rar` (standaard aan; zonder bouwt de app met een melding dat RAR ontbreekt). De bibliotheek bouwt C++ mee
  (zie BUILDING.md). Alle gebruik van de bibliotheek loopt achter één slot: de C++-code is niet veilig voor gelijktijdig gebruik in één
  proces (parallelle uitpakkingen lieten de testbinary af en toe crashen).
- Getest: eenheidstests met een zelfgeschreven RAR-schrijver (opslagmethode, vaste gegevens, niets van derden): uitpakken met mappen,
  hergebruik, een ontbrekend deel, paden buiten de uitpakmap, een kapot bestand. Handmatig op gecomprimeerde archieven (RAR5, solid,
  unicode, herstelgegevens), op een echt meerdelig archief van een sampleset met vijf delen (7 GB, vier deelgrenzen; in 47 seconden
  uitgepakt, 5063 bestanden allemaal even groot als een eerdere uitpakking, de CRC van elk bestand door UnRAR gecontroleerd) en in de
  echte app met een enkel en een tweedelig archief van een kleine testset (alle 37 bestanden byte voor byte gelijk). Eén eigen test met
  een zelfgemaakt tweedelig archief staat op `ignore`: de bibliotheek crasht daar in ongeveer 1 op 5 runs op onze nagemaakte delen,
  terwijl het echte archief 60 van 60 keer zonder fout doorliep. Een archief dat de bibliotheek laat crashen, laat dus de hele app
  crashen; bij echte archieven is dat niet gezien. Alleen op Windows gebouwd en geprobeerd; macOS en Linux volgen in de CI.

### GrandOrgue-pakketten (.orgue) rechtstreeks openen (C6, stap 1)
- Bij "Orgel openen" kun je nu een `.orgue`-pakket kiezen (een zip met de orgeldefinitie en de samples). De app pakt het eenmalig uit in de
  map `pakketten` in de gegevensmap van de app en laadt het daarna als gewone set; de laadbalk toont tijdens het uitpakken de voortgang.
  Een tweede keer openen kost niets: de uitgepakte map wordt hergebruikt zolang het pakket niet verandert (naam, pad, grootte en
  wijzigingstijd bepalen de mapnaam).
- Uitpakken gebeurt in een tijdelijke map die pas bij succes hernoemd wordt: een mislukte poging laat niets halfs achter en het orgel dat al
  geladen was blijft staan. Namen met `..` of een absoluut pad in het archief worden overgeslagen (zip-slip). Bevat het pakket meer dan
  een `.organ`, dan wordt de ondiepste genomen (bij gelijke diepte de eerste op naam); zonder `.organ` volgt een duidelijke melding.
- Het pakket zelf blijft ongemoeid. De uitgepakte map neemt schijfruimte in; opruimen kan door de map `pakketten` te verwijderen (een
  opruimknop is er nog niet). RAR-pakketten volgen in een volgende stap, na een controle van de licentie van de uitpakbibliotheek.

### Geheugenschatting vooraf telt unieke bestanden (F2)
- De schatting van het geheugen dat het begin van de opnamen vraagt (`preload_buffers_per_label`) telde per pijp: een attack, de releases en
  de tremulantlaag, ook als pijpen of registers hetzelfde bestand delen. De laadroute laadt elk uniek (bestand, segment) maar één keer. De
  schatting telt nu ook de unieke paren, met dezelfde sleutel als de laadroute; een verwijzing naar een andere pijp blijft als één buffer
  tellen (voorzichtig). Daardoor lag de schatting vroeger tot ×2,4 (drie surround-uitvoeringen van één set) en ×3,4 (één andere set)
  te hoog; in andere sets was het verschil klein of nul.
- Gevolg: de geheugenrem, de waarschuwing "past niet in het vrije geheugen" en het plafond voor volledig geladen samples (F1) grijpen
  alleen nog in als het orgel echt zoveel vraagt. Voor een orgel met opgeslagen opnameposities verandert er niets (de rem werkt alleen
  op een nieuw orgel zonder opgeslagen keuze). Geen klankwijziging en geen wijziging in wat er geladen wordt. Gemeten in de app: een
  demo-orgel gaat van ~4088 naar ~2784 MB geschat, precies de factor van de telling (×1,47).

### Bouwwerkstroom: de apt-stap van de Linux-bouw kan niet meer eindeloos hangen
- In `release-build.yml` hing de stap "Systeempakketten" van de Linux-bouw drie keer achter elkaar tot hij handmatig werd afgebroken
  (normaal een minuut): de Ubuntu-spiegel `azure.archive.ubuntu.com` antwoordde niet meer. Elke poging heeft nu een eigen tijdgrens
  (bijwerken 2,5 minuut, installeren 10 minuten), apt probeert downloads drie keer met een kortere netwerktime-out, de tweede en
  derde poging schakelen over op `archive.ubuntu.com`, en de hele stap heeft een grens van 25 minuten. Dezelfde pakketlijst; alleen
  de Linux-bouw is geraakt, niets in de app. De stappen van `platform-check.yml` en de updater-publicatie zijn niet aangepast.

### Crescendo van de set als extra voorstel (E4)
- Een leesbare Hauptwerk-set (met veldnamen in de definitie) kan zelf een crescendo meebrengen: een regelaar met trappen die elk een
  combinatie van het soort "crescendotrap" aanzetten. De importer leest die nu: per trap de registers die dan aan staan, via het
  schakelnetwerk van de set (soms met een tussenschakelaar). Het importverslag meldt het aantal trappen en van hoeveel tot hoeveel
  registers de crescendo loopt. Wat niet geraden wordt: een element met de omkeervlag aan (de beginstand en de omkeervlag zijn
  makkelijk te verwisselen), en een combinatie die niet allebei aan- en uitzetten mag; dan blijft de set zonder crescendo. Koppels en
  tremulanten van een trap worden niet overgenomen en in het verslag geteld. Gecomprimeerde definities (veldnamen als letters) hebben
  dit nog niet; die geven geen crescendo.
- In het crescendoscherm komt naast Auto-fill een knop "Van de set" (alleen zichtbaar als de set een crescendo heeft waarvan minstens
  één register in dit orgel staat). De trappen van de set worden beperkt tot de registers die dit orgel heeft (een demo laadt maar een
  deel), zonder lege of dubbele trappen, en gelijkmatig verdeeld over het gekozen aantal stappen; de eerste en de volste trap blijven.
  Er verandert niets zonder dat je op de knop drukt; vraagt bevestiging als de stappen al registers hebben, en Ongedaan maken werkt ook
  hier. Het eigen voorstel van JM-Orgue en alle bestaande crescendo-instellingen blijven ongewijzigd; het geluid ook.
- De vaste combinaties (pistons) van de set zijn bewust nog niet overgenomen: in de leesbare sets zijn bijna alle rijen in de tabel
  de crescendotrappen zelf.
- Test-API: `POST /crescendo/set_voorstel?stages=N` toont het voorstel droog, met leesbare namen. Voorbeeld `crescendo_tonen`
  (`cargo run --release -p vpo-sampler --example crescendo_tonen -- <definitie>`).

### Basmanagement: aangesloten op de uitgang, met een instelscherm (F6, stap 2)
- Het basmanagement uit de vorige stap werkt nu in de uitgang: ná de uitgangscorrectie en vóór de limiter haalt het het laag uit de
  hoofdkanalen en stuurt het, opgeteld, naar één subwooferuitgang (vierde-orde Linkwitz-Riley). De hoofdkanalen zijn alle uitgangen
  behalve de sub. Staat het uit (standaard), dan wordt het overgeslagen en is de uitvoer bit-identiek; de audio-callback krijgt
  daarvoor geen lock of allocatie erbij (de toestand is van de render-closure zelf).
- Instelling onder Algemene Instellingen → Audio uitvoer: "Laag naar een subwoofer (basmanagement)" met de uitgang van de sub, de
  kruisfrequentie (30 tot 250 Hz, standaard 80) en het niveau van de sub (−24 tot +12 dB). Algemeen bij de uitgang, niet per orgel,
  en bewaard in de audio-voorkeuren; het wordt opnieuw toegepast bij het starten, een ander apparaat en het herstel van de audio,
  net als de uitgangscorrectie. Een gekozen sub-uitgang die op het huidige apparaat niet bestaat zet het uit, met een melding.
  In de zeven talen.
- Gemeten in de echte callback met het testsignaal (sinus door de EQ, uitgang 1 hoofdkanaal, uitgang 2 sub, −12 dB):
  bij 30 Hz verdwijnt het laag uit het hoofdkanaal (−12 → −46 dB) en staat het in de sub (−12,4 dB); bij de kruisfrequentie 80 Hz
  staan beide op −18 dB (−6 dB elk, een vlakke som); bij 400 Hz blijft het hoofdkanaal ongewijzigd en hoort de sub niets (−68 dB).
  Uit: ongewijzigd. Instelscherm in de echte app geprobeerd (aan, uitgang, kruisfrequentie, niveau, begrenzing, uit).
- Test-API: `POST /basmanagement` (niet bewaard). Een test meer: een lege lijst hoofdkanalen betekent alle kanalen behalve de sub.
- **Niet gehoord en niet getest met echte luidsprekers en een echte subwoofer**; de meting is op de meters. Alleen met een apparaat
  met meer dan twee uitgangen is de indeling links, rechts en sub echt te gebruiken; bij twee uitgangen is er geen plek voor een
  aparte sub. Niet getest op macOS en Linux.

### Basmanagement, eerste stap: het rekenhart (F6)
- Nieuw in `vpo-audio` (`basmanagement.rs`): de lage tonen van de hoofdkanalen naar één subwooferkanaal. De hoofdkanalen
  krijgen een hoogdoorlaat, de sub de laagdoorlaat van de som van de hoofdkanalen; beide zijn vierde-orde Linkwitz-Riley
  (twee gelijke Butterworth-secties), gerekend in f64 omdat f32 bij een kruisfrequentie van enkele tientallen Hz te onnauwkeurig is.
  Kruisfrequentie 30 tot 250 Hz (standaard 80), niveau van de sub −24 tot +12 dB, kanalen vrij te kiezen; kanalen die geen
  hoofdkanaal of sub zijn blijven ongemoeid. Een ongeldige instelling (sub buiten het apparaat, geen hoofdkanaal) zet de optie uit.
- Vaste regel van de uitgangstrap, vastgelegd in een test: **uit = bit-identiek** (ook na een ongeldige instelling), en de aanroeper
  kan de trap helemaal overslaan (`is_identiteit`). Verder getest: laag- en hoogdoorlaat zakken bij de kruisfrequentie 6,02 dB en
  geven samen een vlakke som (binnen 0,05 dB van 20 Hz tot 4 kHz), een helling van ruim 22 dB per octaaf, de sub krijgt de som van het
  laag, hoge tonen blijven in de hoofdkanalen, onzinnige kruisfrequenties geven nooit een paniek of oneindige uitvoer.
- **Nog niet aangesloten**: deze stap verandert niets aan de klank of de app. De aansluiting op de uitgang (na de zwelkast, voor de
  limiter), de instelling en het scherm volgen in de volgende stap.

### Downloadbare sets: niet meer aanbieden wat al geïnstalleerd is, en als tegel in het raster
- Fout: een set kon onder "Beschikbaar om te downloaden" blijven staan terwijl hij al geïnstalleerd was. Twee oorzaken:
  - De vergelijking met de bibliotheek keek alleen naar de exacte naam of de laatste map (hoofdletters daargelaten). Een Mac
    schrijft een letter als "ä" in een mapnaam als twee tekens (a + trema), het manifest als één, dus de namen leken
    ongelijk (met de oude bouw nagebootst: de kop en de set verschijnen terwijl het orgel er staat). Ook een Hauptwerk-set
    (de definitie staat in `<set>/OrganDefinitions/…`) of een orgel dat anders heet dan de map werd niet herkend.
  - De lijst werd op één moment uitgerekend, direct na de download en vóór het orgel in de bibliotheek stond. Nu wordt hij
    afgeleid van het manifest, de bibliotheek en de sets die de app zelf heeft gedownload, dus hij klopt op elk moment.
- Nieuwe vergelijking (`ui/src/lib/aanbod.js`): ongevoelig voor accenten, hoofdletters, spaties en koppeltekens; een set telt als
  geïnstalleerd als een orgel zijn naam heeft, ergens in zijn pad een map met die naam heeft, of staat op of onder de plek waar de
  app de set zelf neerzette (die plek wordt onthouden).
- De downloadbare sets zijn nu tegels in hetzelfde raster als de orgels (de laatste tegels, met stippelrand en een downloadpijl)
  in plaats van een aparte kop met een eigen raster eronder. Ze verdwijnen zodra de set in de bibliotheek staat.
- Nieuwe test `testscripts/aanbod_test.mjs` (ook in de GitHub-testrun): 20 controles, met de gevallen die de oude regel miste.
  Gedaan in de echte app: bij de huidige bibliotheek geen tegel; met de set tijdelijk uit de bibliotheek één tegel in het raster;
  met de naam en het pad in Mac-schrijfwijze geen tegel (de oude bouw toonde de set dan wél). Jouw bibliotheek is na afloop
  teruggezet. Niet getest: een echte download en de weergave op een Mac.
### Zwelkast van de set gebruiken, per orgel (E5, stap 3)
- Nieuw vinkje onder Instellingen → Klank, "Zwelkast van de set gebruiken", in het blok "Gedrag van de set (dit orgel)". Aan:
  een divisie waarvoor je zelf nog niets instelde begint met de waarden die de set opgeeft. **Anders dan de andere vlaggen staat
  dit ook voor een nieuw orgel standaard uit**, omdat het zwelpedaal er minder diep door kan worden en dat een keuze met de oren is.
- De vertaling: diepte = de demping die de set bij een dichte kast opgeeft (als negatieve dB), kantelpunt = het meetkundig
  gemiddelde van de laagste en hoogste filterfrequentie bij dicht. Begrensd zoals de instelling zelf (diepte −24 tot −5 dB,
  kantelpunt 200 tot 5000 Hz); een set die 3,7 dB opgeeft krijgt dus −5 dB. De kast van een divisie is die waarin de meeste van haar
  registers zitten. Bij een divisie die je zelf instelde (dus niet meer op −20 dB en 800 Hz staat) verandert er niets; uitvinken zet
  divisies die nog precies de waarden van de set hebben terug op de vertrouwde beginwaarden. Onder het vinkje staat wat de set opgeeft.
- Gedaan in de echte app op een Hauptwerk-set met drie zwelkasten: aanvinken zette de twee divisies met een kast op −8 dB en 1744 en
  2328 Hz, uitvinken zette ze terug op −20 dB en 800 Hz, en na wisselen van orgel en terug werden de setwaarden bij het laden toegepast.
  **Niet gehoord**: of dit goed klinkt moet je met je oren beoordelen. Niet getest op macOS en Linux.
- Zes nieuwe tests voor het voorstel (`zwelkast_set.rs`) en een nieuwe test voor de vijfde vlag, de bestaande vlaggentests zijn uitgebreid.

### Fout verholpen: bij een samplemap bleven de vlaggen van het vorige orgel staan
- Het gedrag van de set per orgel (niveaus, overgangen, koppelketen, staartafkap, zwelkast) werd alleen bepaald bij het laden van
  een definitie, niet bij het laden van een samplemap. Daardoor bleven de vlaggen van het vorige orgel in de staat staan en kwamen ze
  bij het opslaan in de instellingen van de map terecht (gezien bij een eigen samplemap: de zwelkastvlag van het eerder geopende orgel).
  Voor een samplemap heeft dat geen invloed op de klank (er zijn geen definitie en geen losse release-opnamen), maar de opgeslagen
  keuze klopte niet. Nu bepaalt ook een samplemap haar eigen vlaggen. Met een geforceerde vlag op het ene orgel gecontroleerd dat de
  samplemap erna haar eigen vlaggen krijgt.

### Zwelkast van de set: de waarden inlezen en tonen (E5, stap 1 en 2)
- Een Hauptwerk-set geeft per zwelkast op hoeveel die dempt als hij dicht is en tussen welke frequenties het filter dan werkt.
  Die waarden worden nu ingelezen (mediaan over de pijpen van de kast) en per zwelkast in het importverslag getoond:
  "de set geeft 7,0 dB demping bij dicht, filter 509 tot 3560 Hz bij dicht en 2033 tot 5086 Hz bij open". Alleen informatie:
  **de klank is niet veranderd**, JM-Orgue gebruikt de waarden nog niet.
- Drie bronnen: de volledige veldnamen van een leesbare definitie (vier sets), de letters van een
  gecomprimeerde definitie (twee sets; afgeleid, zeker voor één formaatversie) en de namen in een Custom Organ
  Design (alleen met een eenheidstest gedekt). Van elk frequentiepaar telt de kleinste waarde als minimum, want in sommige
  sets staan de twee omgedraaid. Alleen een geloofwaardige uitkomst telt (minstens 90 % van de pijpen heeft alle zes de
  waarden, demping 0 tot 60 dB, frequenties 1 Hz tot 40 kHz).
- Geen waarden voor drie grote sets: hun gecomprimeerde bestanden laten velden weg (de standaardwaarde is
  onbekend), dus er is geen betrouwbare mediaan. Liever niets dan een gok.
- Zes nieuwe tests, voorbeeldprogramma `vpo-sampler/examples/zwelkast_tonen.rs` om de regels voor een set te zien.
  Het vinkje "Zwelkast van de set gebruiken" (standaard uit) volgt als stap 3.

### Twee telprogramma's voor de planning (C1, F2)
- `vpo-sampler/examples/loops_tellen.rs`: telt per set hoeveel opnames meer dan één geldige loop hebben,
  met dezelfde validatie als de engine, op een gelijkmatige steekproef per set (standaard 300 bestanden).
  Uitkomst: 7,4 % van de gelezen bestanden heeft er meer dan één; in vijf sets
  is dat 20 à 47 % van alle bestanden, in dertien andere sets nul.
- `vpo-sampler/examples/buffers_tellen.rs`: zet de geheugenschatting van de app (buffers per pijp) naast het aantal
  unieke (bestand, segment)-paren. Het laden dedupliceert al correct (één bestand is één buffer), maar de schatting
  vooraf telt per pijp en is bij sets met gedeelde bestanden te hoog, tot ×2,4 en ×3,4 bij twee grote sets.
- Alleen meetgereedschap in `examples/`; de app en de klank zijn niet veranderd. De uitkomsten staan in
  `Optimalisatie Nov 2026\C1-uitkomst.md`, `F2-uitkomst.md`, `C5-uitkomst.md` en `D4-uitkomst.md`.

### Stille staart van release-opnames afkappen (D7, tweede deel)
- Een release-opname (de kerkakoestiek na het loslaten van een toets) eindigt vaak in
  een stuk dat zo zacht is dat niemand het hoort, maar dat toch tot het einde van het
  bestand wordt meegemengd en een stemplaats bezet. Nieuw: dat stille slot wordt bij het
  laden weggelaten, alleen voor release-opnames, alleen als het orgel dat aan heeft.
  Gemeten op twee echte sets: bij −90 dBFS is gemiddeld 8,5 % en 15,0 % van alle
  release-frames zulke stille staart; bij −70 dBFS 28 % en 33 %.
- Per orgel een vinkje onder Instellingen → Klank, "Stille staarten afkappen" (vierde
  vlak in "Gedrag van de set"), met dezelfde regel als de andere drie: **orgels die al
  opgeslagen instellingen hebben houden het oude gedrag (uit), nieuw geïnstalleerde
  orgels krijgen het standaard aan**. Daarnaast een algemene drempel in dB
  (−120 tot −60, standaard −90). Een wijziging werkt na het opnieuw laden van het orgel.
- Wat er precies gebeurt: alles tot en met het laatste venster van 10 ms waarin de piek
  (over beide kanalen) de drempel haalt blijft **bit voor bit** gelijk; alleen wat daarna
  komt valt weg, en er blijft altijd minstens één venster. Samples met looppunten
  (aangehouden klank, of een release uit hetzelfde bestand als de aanslag) worden nooit
  geknipt. Een afgekapte kopie krijgt een eigen plek in de laadcache, zodat hij nooit met
  een aanslag uit hetzelfde bestand wordt gedeeld. Het knippen gebeurt op de laadthread;
  de audio-callback is niet veranderd.
- Gemeten in de echte app (GrandOrgue-set, 22 registers, tien noten, loslaten): met de
  afkap aan werden 204 release-samples afgekapt (4,05 miljoen frames), daalden de
  stem-seconden na het loslaten met 6,6 % (861 → 804) en was het stil 0,5 s eerder
  (13,0 → 12,5 s). Met de afkap uit: nul afgekapt. Nieuwe tellers in `/status` onder
  `loader` (`staart_afgekapt_samples`, `staart_afgekapt_frames`).
- Tests: negen eenheidstests (bit-gelijkheid van het behouden deel, drempel in de goede
  richting, precies op de drempel, looppunten, stereo, lege en stille samples) en een
  per-orgel-test voor de nieuwe vlag.
- Niet gedaan: een A/B-opname van de klank (het behouden deel is per test bit-gelijk, de
  weggelaten staart is zachter dan de drempel), het nieuw-orgel-pad in de echte app (een
  nog nooit geopend orgel laden zou de instelwizard voor jou overslaan; alleen met
  eenheidstests gedekt), en macOS en Linux (alleen via de platformcontrole in de CI).
  Uit D7 bewust niet: loops filteren en release-uitlijning.

### Beveiliging van de webview: CSP en ontwikkelaarstools (B3)
- De webview had geen Content-Security-Policy (`csp: null`). Nu laat hij alleen laden
  van de app zelf, plus precies wat de UI nodig heeft: afbeeldingen van
  `upload.wikimedia.org` (zoeken naar orgelfoto's) en uit het asset-protocol, en
  verbindingen naar `api.github.com` (nieuwe versie), `raw.githubusercontent.com`
  (lijst met samplesets) en `formspree.io` (feedbackformulier). Scripts alleen uit de
  app en geen `eval`; stijlen mogen inline (Svelte en de notatieweergave zetten ze).
  Geen frames, geen `object`. De ontwikkelserver krijgt geen CSP.
- De ontwikkelaarstools (rechtsklik → Inspecteren, F12) zaten in elke releasebouw.
  Dat is nu een aparte cargo-feature: een gewone release heeft ze niet, een
  ondersteuningsbouw met `cargo build --release -p vpo-app --features devtools` wel
  (te combineren met `asio`). Een debugbouw heeft ze altijd. Beschreven in
  `BUILDING.md`.
- Getest in de echte app (Windows, release): hoofdvenster met alle tabbladen en
  subtabbladen van Orgel-Instellingen en Algemene Instellingen, een paneelvenster
  (registers schakelen) en het notatievenster (notenschrift en klavar) laden en
  werken zonder één overtreding. Een negatieve controle bewijst dat de CSP werkt: een
  afbeelding of `fetch` naar een niet-toegestane host en `eval` worden geblokkeerd, en
  GitHub, de samplesets-lijst, Wikimedia en de IPC-aanroepen niet.
- Niet getest: het feedbackformulier zelf (er is geen bericht verzonden; alleen is
  gecontroleerd dat de host bereikbaar is), de bouw op macOS en Linux (daar zijn de
  schema's `ipc:` en `asset:` zonder `http://…localhost` ook toegestaan, maar het is
  niet uitgeprobeerd), en het kiezen van een achtergrondtextuur via het
  asset-protocol (dat protocol is in de app niet ingeschakeld, dus dat was al zo).
  Voegt een latere wijziging een nieuwe externe bron toe, dan moet die host in de
  CSP; de webview blokkeert hem anders stil.

### README en website: eigen sterke punten vooraan, met luidsprekercorrectie (C7)
- In de vergelijkingstabel staan nu de dingen die JM-Orgue alleen heeft vooraan
  (afstandsbediening, live notatie, hoofdtelefooncorrectie, nieuw: luidsprekercorrectie,
  GrandOrgue-samplesets), en de punten waarop de drie gelijk zijn onderaan.
  De inhoud van de bestaande rijen is niet veranderd, alleen hun volgorde.
- Nieuwe rij "Luidsprekercorrectie (1000+ gemeten modellen)", naast de
  hoofdtelefooncorrectie. De catalogus telt 1095 modellen.
- De kaart "Hoofdtelefoon-EQ" heet nu "Hoofdtelefoon en luidsprekers" en zegt eerlijk
  dat de curve van een luidspreker bij het kiezen online wordt opgehaald (een eenmaal
  gekozen correctie blijft bewaard). Op de website vertaald in de zeven talen.
- Zoals besloten: geen Masterpiece-kolom, geen datum of bronnenlijst erbij, en geen
  Sweelinq-prijzen.

### Stemroof bij een volle kap nagelopen en vastgelegd (D7, eerste deel)
- De volgorde waarin stemmen wijken als de polyfonie-kap bereikt is, is nagelopen
  en komt overeen met wat bedoeld is: eerst uitfadende release-staarten (stilste
  eerst), dan overige staarten (oudste eerst), dan losgelaten pijpen (stilste
  eerst), en pas daarna de oudste klinkende pijp. Een stem van minder dan 20 ms
  oud wordt overgeslagen; zijn alle stemmen zo jong, dan kiest de kap alsnog (die
  blijft hard). Een hoorbaar slachtoffer krijgt een fade van 20 ms (pijp) of
  30 ms (staart) in plaats van een harde knip.
- Nieuw: drie tests die die volgorde vastleggen (`stemroof_…` in
  `audio_tests/release_tests.rs`), met een negatieve controle (twee klassen
  verwisseld laat de test falen). Tot nu toe was `pick_victim` niet rechtstreeks
  getest. **Geen codewijziging, de klank is ongewijzigd.**
- Bewust niet veranderd, met reden: bij de klinkende pijpen telt alleen de
  leeftijd. "Oudste én zachtste" zou een hoorbaarheidsmaat per stem vragen, en die
  bestaat niet: de omhulling van een aangehouden pijp is altijd 1,0 en het niveau
  van de sample is niet per stem bekend. Of het nodig is hangt af van hoe vaak
  klinkende pijpen bij de kap (standaard 1024) echt wegvallen; dat is niet
  gemeten. Een teller voor gestolen klinkende pijpen in een volle tutti zou dat
  antwoord geven. De staartafkap (tweede deel van D7) maakt stemmen vrij vóórdat
  het zover komt.
- Waargenomen en zo bedoeld: bij meer dan 64 nieuwe stemmen boven de kap in één
  callback wordt het slachtoffer direct weggehaald in plaats van uitgefaded (de
  noodgrens). De commandoafvoer begrenst het aantal nieuwe stemmen per callback
  (`drain_mag_door`), dus dat gebeurt alleen bij een extreme akkoordaanslag.

### Testmodules uit de grote bronbestanden (B8)
- De 34 testmodules uit `audio.rs` (12), `commands.rs` (12) en `state.rs` (10) staan nu
  elk in een eigen bestand in `src-tauri/src/audio_tests/`, `commands_tests/` en
  `state_tests/`. De bestanden zelf zijn daardoor zo'n 4.200 regels korter
  (`audio.rs` 7.931 → 6.382, `commands.rs` 12.714 → 11.580, `state.rs` 7.180 → 5.699).
- Alleen verplaatst: elke module blijft een kind van hetzelfde bestand (dezelfde
  modulepaden, dezelfde toegang tot privé-items, dezelfde testnamen). Bewezen met
  een vergelijking met de vorige versie: de productiecode is regel voor regel
  gelijk, de testcode is gelijk op de inspringing na (regels in meerregelige
  strings zijn niet aangeraakt), en de lijst van 499 testnamen is identiek.
  Geen codewijziging, geen klankverandering.
- De losse hulpfuncties voor tests die midden in het productiebestand staan
  (`#[cfg(test)] fn ...`) blijven waar ze staan.

### Uitgangstrap: vaste regel "uit kost niets" vastgelegd (F6)
- Nieuwe test `uitgangsopties_die_uit_staan_laten_de_uitvoer_bit_identiek`: voor de
  twee EQ-trappen in de uitvoer (orgel-EQ en uitgangscorrectie) geldt elke vorm
  van "uit" (geen banden, band uitgeschakeld, band voor een ander kanaal, 0 dB
  voorversterking) als identiteit en verandert de keten geen enkele bit, ook niet
  bij nul, negatieve nul en subnormale waarden. Een negatieve controle met een
  echte band bewijst dat de vergelijking gevoelig is.
- Alleen een test, geen codewijziging. Basmanagement (een subwooferkanaal) is nog
  niet gebouwd; zodra het er is, krijgt het in dezelfde test een eigen regel.

### Hauptwerk: ontbrekende samplepakketten worden gemeld (E10)
- Een volledige Hauptwerk-definitie die samples uit een pakket nodig heeft dat niet
  op schijf staat, liet die pijpen er stil uit vallen. Nu staat in het
  importverslag welke pakketten de definitie nodig heeft (met hun naam uit de tabel
  `RequiredInstallationPackage`, anders "pakket N"), of ze gevonden zijn en waar,
  en een waarschuwing "Ontbrekende samplepakketten: ... Zet die in de map
  OrganInstallationPackages". Een ontbrekend samplepakket maakt het orgel
  "onvolledig"; een ontbrekend beeld- of documentatiepakket telt niet mee.
  Dit gebruikt dezelfde pakketstatus als de CODM-import al had.
- Geen verandering in het laden zelf of in de klank. Drie tests met verzonnen
  definities (alles aanwezig, samplepakket weg, geen vereistentabel).

### Instellingenbestanden en bovenbalk: twee kleine controles (F8)
- Een instellingenbestand dat de app inleest mag niet groter zijn dan 8 MB (echte
  bestanden zijn tientallen kilobytes). Dat geldt voor het importeren van
  instellingen en voor de `.jm-settings.json` die naast een orgel kan staan, ook
  als die uit een gedownloade set komt. Er staan geen bestandspaden in de
  instellingen, en het hoofdvolume wordt bij het toepassen al begrensd, dus een
  pad-controle was niet nodig.
- Nieuw script `testscripts/check_bovenbalk_lengte.py`, ook in de GitHub-testrun:
  het telt per taal de tekens van de bovenbalk-labels en faalt bij een te lange
  vertaling. Het meet geen pixels (dat vraagt een echt venster), het is een
  vangnet.

### Gedrag van de set, per orgel; koppelketen volgt de set (F7)
- Drie dingen die de set zelf bepaalt, gelden nu per orgel: de niveaus van de
  maker (E1), de crossfade van de maker bij het loslaten (D3) en nieuw: of
  GrandOrgue-koppels doorketenen zoals de set wil (F7). **Orgels die al
  opgeslagen instellingen hebben houden het oude gedrag, nieuw geïnstalleerde
  orgels krijgen het standaard aan.** Elke keuze heeft een vinkje onder
  Instellingen → Klank, "Gedrag van de set (dit orgel)"; een eigen keuze wordt
  bewaard en wint daarna altijd. Een wijziging werkt na het opnieuw laden.
- Koppelketen: de vijf `CoupleToSubsequent…`-sleutels van een GrandOrgue-koppel
  bepalen of het koppel doorwerkt via andere koppels (Zwelwerk→Hoofdwerk plus
  Hoofdwerk→Pedaal ⇒ Zwelwerk ook op het pedaal). JM-Orgue las ze niet en liet
  alle koppels ketenen, terwijl ze in de geteste sets vrijwel overal op "nee"
  staan. Nu: bij "alle vijf nee" ketent het koppel niet, bij minstens één "ja"
  wel (een benadering, want wij hebben één vlag per koppel); zonder sleutels en
  voor speciale koppels (unison-off, melodie, bas) verandert niets.
- Het globale vinkje voor de niveaus (nog niet uitgebracht) is hiermee vervangen
  door dit per-orgel-vinkje; de test-API kent nu `POST /orgel_vlaggen` met het
  orgelpad.

### Dependabot voor de GitHub-acties
- Nieuw `.github/dependabot.yml`: elke week een controle op nieuwe versies van de
  vastgepinde acties (B5). Dependabot stelt een kleine pull request voor met de
  nieuwe commit-SHA en versie; er wordt niets automatisch samengevoegd.

### Vergelijkingstabel op de README en de website
- Hauptwerk-samplesets: bij Sweelinq nu "nee" (was een vinkje).
- Nieuwe regel "Sampleset-bibliotheek": JM-Orgue en Sweelinq een vinkje,
  Hauptwerk Advanced "nee" (README: kruisje, website: streepje zoals de rest).
  Vertaald in de zeven talen van de website.

### Tests zonder samplebibliotheek: fixtures voor de import (E11)
- Zeven nieuwe tests met verzonnen Hauptwerk-definities (`hauptwerk_fixtures_tests.rs`),
  zonder dat er een sampleset op schijf staat: meerdere attacks per laag (de
  eerste regel van het bestand wint), een schakelnetwerk met een lus (eindigt,
  zelfde uitkomst), met een spiegel (geen dubbele telling, onafhankelijk van de
  volgorde van de regels), een netwerk dat dieper is dan acht stappen, en de
  beginstand van een register.
- Twee van de tests leggen bewust het huidige gedrag vast waar nog niets
  gebouwd is (de selectiecriteria van een attack en de beginstand worden niet
  ingelezen); ze zijn als zodanig benoemd en horen te worden aangepast als dat
  verandert. Zonder codewijziging.

### Samplepaden hoofdletterongevoelig op Linux en macOS (E7)
- Sets worden op Windows gemaakt, waar hoofdletters in map- en bestandsnamen
  niet uitmaken. Staat een map op schijf als `bourdon` terwijl de definitie
  `Bourdon` noemt, dan laadde zo'n set op Linux geen enkele sample. Nieuw: een
  pad uit de definitie wordt onderdeel voor onderdeel opgelost tegen wat er
  werkelijk op schijf staat (eerst een exacte treffer, anders het onderdeel dat
  op hoofdletters na gelijk is). Van elke map wordt de inhoud eenmaal gelezen.
  Geldt voor Hauptwerk-, Hauptwerk-Custom-Organ- en GrandOrgue-definities, en
  ook voor het vinden van de map `OrganInstallationPackages` zelf (die stond
  er op Linux alleen in precies die schrijfwijze).
- Op Windows verandert er niets: daar blijft het dezelfde samenvoeging als
  voorheen. Is er geen overeenkomst, dan blijft het pad zoals de definitie het
  noemt, dus een ontbrekend bestand blijft ontbreken zoals voorheen.
- Zeven tests voor het opzoeken zelf; de Linux- en macOS-bouw is gecompileerd
  maar niet uitgevoerd, en er is nog geen echte set met afwijkende hoofdletters
  op Linux geprobeerd.
- Nieuwe integratietest `set_met_andere_hoofdletters_op_schijf_vindt_pakket_en_sample`:
  een set waarvan de mappen op schijf in andere hoofdletters staan dan in de
  definitie, helemaal door de importer heen. Op Windows en macOS (niet
  hoofdlettergevoelig) draait die ook, maar bewijst daar niets; het echte bewijs
  levert de testrun op Linux in GitHub Actions.

### Hauptwerk: crossfade-duur van de release uit de definitie (D3)
- De importer leest `ReleaseCrossfadeLengthMs` (1 tot 3000 ms) per release en
  geeft die door aan de motor, voor de speellaag en voor de tremulantlaag. De
  motor kon dat al (voor GrandOrgue-sets) en gebruikt de duur van de maker dan
  in plaats van de automatische duur per noot. Op twee van de geteste sets gaat
  het om 3000 tot 5000 release-keys. Alleen voor sets waarvan de definitie het
  veld met naam geeft; bij gecomprimeerde definities blijft alles zoals het was.
- Instelbaar per orgel (zie "Gedrag van de set, per orgel"): Instellingen →
  "Overgangen van de maker bij het loslaten"; `JM_ORGUE_OVERGANGEN=uit` zet het
  voor alle orgels uit.
- Niet gedaan: de loop-crossfade van de maker (de motor gebruikt al de langst
  mogelijke blend), de tremulant-golfvormen per pijp en het windstelsel.

### Geheugenplafond volgt het vrije geheugen, op Windows, Linux en macOS (F1)
- Nieuwe module `geheugen.rs`: het totale en het beschikbare geheugen per
  platform (Windows `GlobalMemoryStatusEx`, Linux `/proc/meminfo`, macOS
  `sysctl` en `host_statistics64`). Tot nu toe kende de app alleen op Windows
  het totaal, en nooit wat er vrij was.
- Bij elk orgel dat geladen wordt, stemt de app het plafond voor volledig
  geladen samples af op wat er dan vrij is, na een reserve voor het systeem
  (het grootste van 256 MB en een twintigste van het geheugen) en na de
  preload van het orgel zelf. Het ingestelde plafond blijft de bovengrens: het
  afgeleide plafond kan alleen lager uitvallen, nooit lager dan 256 MB. Met
  ruim vrij geheugen verandert er niets.
- Instelbaar: vinkje "Geheugenplafond volgt het vrije geheugen" in
  Instellingen (standaard aan, per pc bewaard) met een regel die vrij geheugen
  en het geldende plafond toont; test-API `POST /geheugen_volgt_vrij` en
  `geheugen` in `/status`. Zeven talen.
- De waarschuwing vóór het laden meldt nu ook als de preload van het orgel niet
  in het vrije geheugen past (met wat er vrij is en welke reserve), niet alleen
  ten opzichte van het totaal. De preload-schatting telde alleen lagen met een
  perspectief-label; bij sets zonder labels was die 0. Lagen zonder label
  tellen nu mee in dit nieuwe plafond en in de nieuwe waarschuwing; de bestaande
  rem op "alle posities laden" rekent ongewijzigd.
- Op Linux en macOS werkt het totaal geheugen nu ook voor de bestaande RAM-rem
  en het standaardplafond (30 % van het geheugen in plaats van vast 1,5 GB), net
  als op Windows. Die code is daar alleen gecompileerd, niet uitgevoerd.
- Nieuw script `testscripts/geheugen_herhaald_laden.py`: laadt een groot en een
  klein orgel om en om en controleert dat het geheugen van de vorige lading
  terugkomt en niet groeit (gemeten: 503 → 514 → 517 MB bij het grote orgel,
  ~120 MB na het kleine).

### Melding in de statusbalk als de interpolatie lichter wordt gemaakt (C4)
- Schakelt de dynamische ontlasting (0.9.30) over op lineaire in plaats van
  kubische interpolatie, dan toont de statusbalk nu "· lichte interpolatie"
  (twee seconden na de laatste keer; tooltip in zeven talen legt uit wat te
  doen). Ook in `get_status` en in de test-API (`licht_interp_actief`,
  `callbacks_met_stemmen`). Alleen tellers en een tijdstempel in de callback:
  de klank is niet veranderd.
- Gemeten hoe vaak de terugval optreedt (grote surround-set, 20 s per situatie): bij
  4 of meer mengkernen praktisch nooit (0 tot 0,05 % van de callbacks), bij 2
  kernen 1,6 %, bij 1 kern en ~1100 stemmen altijd — en dan is de CPU nog
  steeds vol. Meer mengkernen helpt veel meer dan lichtere interpolatie.
- SIMD voor de interpolatielus is niet gedaan: de winst is hooguit ~15 % van de
  menspas en de lus vraagt een aparte route voor het rechte stuk (D6).

### Realtime-prioriteit van de mengwerkers per platform, met melding (D2)
- Nieuwe module `rt_prioriteit.rs`. De mengwerkers krijgen bij hun start de
  prioriteitsklasse van het besturingssysteem: Windows `TIME_CRITICAL` (zoals
  al het geval was), Linux `SCHED_FIFO` (prioriteit 20) en macOS het Mach
  time-constraint-beleid. Op Linux en macOS deed de app hierover tot nu toe
  niets. Dit verandert alleen wanneer een werker aan de beurt komt, niet wat
  hij rekent: de klank blijft bit-identiek.
- **MMCSS "Pro Audio" is bewust niet de standaard.** Gemeten op Windows (grote surround-set, ~1090 stemmen, 4 stukken, alle
  16 logische kernen bezet door ander werk): alleen `TIME_CRITICAL` 275–395
  overschrijdingen per 20 s, MMCSS + `TIME_CRITICAL` 1614–1730, geen klasse
  930–1085; zonder druk 0 tegen 1–23. Op Windows blijft dus `TIME_CRITICAL`;
  MMCSS is alleen te proberen met `JM_ORGUE_RT=mmcss`.
- Weigert het systeem de klasse (op Linux zonder rtprio-limiet of
  `CAP_SYS_NICE`), dan staat er één logregel met de foutcode en toont
  Instellingen een melding met wat helpt. Op Linux wordt `SCHED_FIFO` ook
  overgeslagen als er niet minder werkers dan kernen zijn, zodat spinnende
  realtime-werkers de audiothread niet kunnen uithongeren. rtkit is niet
  ingebouwd.
- Instelbaar: vinkje "Realtime-prioriteit voor het mengen" in Instellingen
  (standaard aan, per pc bewaard; bouwt de werkerpool opnieuw), test-API
  `POST /rt_prioriteit` `{"on": false}` en de status in `/perf/slechtste` en
  `/status` (`rt` / `realtime_prioriteit`). Vertaald in zeven talen.
- Getest op Windows (tests, mutatiecontrole, meting hierboven). De Linux- en
  macOS-code is voor die doelen gecompileerd (`cargo check --target`) maar niet
  uitgevoerd.

### Frontend-afhankelijkheden: `npm audit fix` (zonder major-sprong)
- `npm audit` meldde 13 kwetsbaarheden (6 hoog, 6 matig, 1 laag). Na
  `npm audit fix` zijn dat er 8 (1 hoog, 6 matig, 1 laag): de vijf hoge die
  binnen dezelfde hoofdversie op te lossen waren zijn weg (`nanoid`, `postcss`,
  `rollup` 4.57 → 4.68, `source-map-js`, `undici`). Alleen `package-lock.json`
  veranderde; `package.json` niet.
- De rest (`vite` 5, `esbuild`, `svelte` 4 en hun plug-ins) heeft geen fix
  zonder overstap naar Vite 6+ of Svelte 5; dat is een apart project. Het gaat
  om bouwgereedschap en ontwikkelserver: `npm audit --omit=dev` (wat er
  daadwerkelijk wordt meegeleverd) geeft 0 meldingen.
- Gecontroleerd: de frontend bouwt en de uitgeleverde bundel is identiek aan
  die van vóór de update (dezelfde bestandsnamen met dezelfde inhoudshash,
  10 bestanden, 3333 KB), dus er is niets in de app dat anders kan werken.

### Opruiming: clippy en dode code (geen wijziging in de klank)
- Waarschuwingen in de vijf crates en `jm-midimon`: **310 → 124** (gewone
  build; met testcode en voorbeeldprogramma's erbij 160), en
  `cargo clippy --all-targets` geeft geen fout meer.
- Automatisch toegepast (`cargo clippy --fix`): ongebruikte imports,
  `map_or(true/false, ..)` → `is_none_or`/`is_some_and`, `% n == 0` →
  `is_multiple_of`, `div_ceil`, `derive(Default)`, samengevoegde `if`s, een
  `while let` die een `for` werd. De gelijkheidstests van de mengkern en alle
  andere tests bleven groen; de ingekorte `f32`-literal in `effects.rs` is
  bit-identiek nagerekend.
- Dode code verwijderd: de ongebruikte opdrachten `LoadSamples`,
  `RegisterFullSample` en `ClearSamples` met hun handlers in de audiothread
  (nergens aangemaakt), `SampleSource`, `AudioPlayer::load_samples`,
  `pick_default_release`, drie ongebruikte DTO's in `commands.rs`, de
  `MidiCommand::Shutdown`, het ongelezen `ble_learn_rx`-veld, negen
  ongebruikte methoden van `AppState` (de `wait_for_cc_*`-helpers,
  `voice_count`, `is_stop_drawn`, `stop_id_exists`, `toggle_stop`,
  `set_preset_bindings`), de ongelezen velden van drie notatie-opdrachten
  (`old`, `texts`, `spans`), `GrandOrgueLoader::load_sample` en
  `BackgroundMixer::clear`/`volgende_sample`.
- Alleen in tests gebruikt, dus `#[cfg(test)]`: `read_voice`,
  `mix_stereo`, `mix_interleaved`, `undo_len`/`redo_len` en
  `hauptwerk::build_definition` (sinds E1 alleen nog een tweeling voor tests).
  `AUTOSTART_VALUE_NAME` en `current_exe_path` kregen `#[cfg(target_os =
  "windows")]`, net als hun enige gebruiksplekken. Niet op Linux of macOS
  gecompileerd (dat kan hier niet); de CI laat dat zien.
- `MISC_CC_*`-functies hernoemd naar kleine letters (`non_snake_case`), twee
  testopstellingen met `0.7071` kregen `FRAC_1_SQRT_2` (clippy-fout), en een
  testbewering `!leeg || true` (altijd waar) is vervangen door een eerlijke
  opmerking.
- Bewust niet gedaan: de ~110 stijlwaarschuwingen die oordeel vragen
  (`type_complexity`, `too_many_arguments`, `needless_range_loop`,
  `manual_clamp`, doc-opmaak) en de ongebruikte velden in de nooit gebruikte
  bibliotheekonderdelen van `vpo-audio` (de hele `engine`), `SamplePool`,
  `GrandOrgueLoader` en `CustomOrganBuilder`: die verwijderen is een besluit
  over de hele code, geen opruiming.

### Workflows: acties van derden vastgepind op een commit
- `release-build.yml` geeft de updater-sleutel (`TAURI_SIGNING_PRIVATE_KEY`) aan
  jobs waarin acties van derden draaien die op een verschuivende tag stonden
  (`@v2`, `@stable`): wie die tag verlegt, draait code in een job met de
  sleutel. Alle veertien verwijzingen (ook in `tests.yml` en
  `platform-check.yml`) staan nu op de commit-SHA, met de versie als
  commentaar: `softprops/action-gh-release` v2.6.2, `Swatinem/rust-cache`
  v2.9.3 en `dtolnay/rust-toolchain` (tak `stable`).
- Bij `dtolnay/rust-toolchain` komt het kanaal normaal uit de refnaam; bij een
  SHA is dat weg. Daarom staat overal expliciet `toolchain: stable` (de
  macOS-job houdt zijn `targets`). Elke SHA is via de GitHub-API gecontroleerd
  tegen de officiële repository en de drie bestanden zijn als YAML ingelezen.
- Niet gedaan: de acties van GitHub zelf (`actions/*`) blijven op hun tag, en
  er is geen Dependabot-configuratie die de pins bijwerkt; zonder die
  bijwerking moeten ze met de hand worden vernieuwd. Niet in CI gedraaid (dat
  start een workflow); de eerstvolgende releasebuild laat zien of de pins
  werken.

### Test-API: webpagina's op dezelfde pc kunnen de API niet meer aanroepen
- Met `--test-api` luistert de server op 127.0.0.1 zonder token. Een webpagina
  in een browser op dezelfde computer kon er daardoor verzoeken naartoe sturen
  (bijvoorbeeld POST naar `/sampleset/trim` of `/remote/enable`), ook met
  DNS-rebinding. Nu krijgt een verzoek met een `Origin`-header (elke browser
  stuurt die bij cross-origin- en POST-verzoeken, ook de preflight) een 403, en
  een `Host` buiten `127.0.0.1:<poort>` en `localhost:<poort>` ook. Een
  ontbrekende `Host` (rauwe HTTP/1.0-client) blijft toegestaan: die kan geen
  browser zijn.
- Ongewijzigd: curl, Node's `fetch` (de MCP-server) en Python sturen geen
  `Origin` en werken zoals eerst (gecontroleerd). De afstandsbediening (token,
  0.0.0.0) wordt niet geraakt: haar eigen pagina stuurt wél een `Origin`.
- Het logboek krijgt de eerste geweigerde poging en daarna elke honderdste,
  zodat een pagina die blijft proberen het niet vol schrijft.
- Drie unittests en een proef tegen de echte app: 200 voor gewone verzoeken,
  403 voor `Origin`, rebinding-`Host`, preflight en `/remote/enable`, en de
  instellingen van de afstandsbediening bleven ongewijzigd.

### Logboek schrijft niet meer op de audiothread
- Het logbestand werd synchroon geschreven achter een mutex, en in de
  render-closure van de audio staan ruim dertig `info!`/`warn!`-aanroepen bij
  configuratiecommando's (en de belastingswaarschuwing). Zo'n regel deed dus een
  schijfschrijfactie op de audiothread: een trage schijf of een virusscanner
  was genoeg voor een hapering. De bestandslaag gaat nu via `tracing-appender`
  (niet-blokkerend): de aanroeper formatteert en legt de regel in een kanaal,
  een eigen thread schrijft. Zit het kanaal vol (128.000 regels) dan valt een
  regel weg in plaats van dat de audio wacht.
- De bestandslaag blijft vóór de stderr-laag, zodat het logbestand de laatste
  regel ook krijgt als een starter de stderr-pipe nooit leegt.
- `main()` komt nooit aan zijn einde (Tauri beëindigt het proces zelf), dus een
  guard in `main` zou nooit worden gedropt. Bij het afsluiten, en aan het eind
  van `prepare_for_update` (de updater doet daarna `exit(0)`), wacht de app
  daarom kort tot de wachtrij leeg is (`laat_leeglopen`, hoogstens 300 ms, via
  een teller van verzonden en weggeschreven regels; de schrijfthread blijft
  doorlopen). Vlak vóór het geforceerde einde van de afsluit-waakhond wordt het
  bestand wel definitief gesloten.
- Nieuw: `src-tauri/src/logging.rs` met negen tests, onder meer dat een
  stilstaande schijf de aanroeper niet ophoudt, dat de laatste regels bij het
  afsluiten er nog in komen, en negatieve controles die laten zien dat de oude
  opzet de aanroeper wél ophield en dat een omgekeerde laagvolgorde de laatste
  regel kost. Nieuwe afhankelijkheden: `tracing-appender` en het kleine
  `symlink`.
- Gemeten in de app (150 commando's, daarna direct afsluiten, oud en nieuw
  afgewisseld): alle 150 logregels van de API-kant en van de audiothread staan
  in het bestand, bij beide. Op deze computer is er geen meetbaar verschil in
  snelheid of afsluitduur; het voordeel zit bij een trage of stilstaande schijf.
- Niet opgelost: de logaanroepen in de callback formatteren nog (een
  allocatie). Dat hoort bij D1.

### Hulpmiddel: vaste referentieproef (`testscripts/referentieproef.py`, geen wijziging in de app)
- Eén herhaalbare proef in plaats van losse noten: een vast MIDI-bestand
  (`testscripts/testdata/referentieproef.mid`, zes aangehouden noten van MIDI 36
  tot 96 en drie staccatonoten) wordt via de test-API per register afgespeeld
  en opgenomen; `vergelijk` zet twee opnamen of mappen naast elkaar per noot en
  per register: niveau, balans tussen de noten, toonhoogte in cent, aanzet en
  uitsterven. Bouwt op `ab_vergelijk.py` en `docs/AB_KLANKPROTOCOL.md` (sectie 7
  beschrijft de procedure, ook voor een referentieopname van GrandOrgue of
  Hauptwerk).
- Bedoeld als vangnet voor C1, C2 en C4: dezelfde set voor en na een wijziging.
  Gemeten ruisvloer van de methode: twee identieke opnamen geven niveau
  +0,0 dB, toonhoogte 0,0 ct, aanzet en uitsterven ×1,00 tot ×1,05. Dezelfde set
  met de niveaus van de maker aan tegen uit geeft precies +20,0 dB op elke noot
  en verder niets.
- De herhaalbaarheidsproef bracht drie meetfouten aan het licht die zijn
  hersteld: de grondtoon is de laagste sterke deeltoon (de sterkste piek
  wisselde in de bas, 6 ct), uitsterven wordt vanaf −3 dB gemeten (de uitlijning
  hing van het niveau af, ×1,24 schijnverschil), en op meerdere diepten omdat een
  zachte opname −40 dB onder de ruisvloer laat. `referentieproef.py zelftest`
  controleert het hulpmiddel op synthetische opnamen met bekende waarden.
- Nog niet gedaan: een opname uit een referentiespeler (GrandOrgue staat niet
  op de ontwikkelcomputer; het is een handmatige sessie per register).

### Tests: hobbelmeter voor het loslaten (geen wijziging in de klank)
- Nieuwe testmodule `src-tauri/src/hobbelmeter_tests.rs`: een gesynthetiseerde
  pijptoon gaat over honderden verschillende loslaatmomenten (120 per noot, zes
  noten van MIDI 36 tot 96) over in zijn release-sample, met de echte stemmen,
  `crossfade_in`, `ReleaseAlignTable` en `release_fade_ms`. De meter geeft de
  grootste zakking en bult van het niveau ten opzichte van het coherente
  verloop. Gemeten basislijn met uitlijning: mediaan 0,01–0,04 dB, grootste dip
  tot 3,2 dB (de tabel heeft 16 × 16 vakjes); zonder uitlijning mediaan 3,6–4,4 dB
  en tot 7,1 dB. Een instant-start van de release geeft een bult van 5,7 dB en
  wordt gevangen.
- Aparte tests voor het startpunt van de release (aansluiting op de klinkende
  golf), de geschaalde release na loslaten tijdens de aanzet (gain 0,2–1,0), de
  staart die na een staccatonoot uitfadet zonder bult, en de uitlijntabel bij
  te korte of stille data.
- "Oneffenheid" is in JM-Orgue het verschil per pijp van het windmodel: met
  verschil 0 klinken twee pijpen met verschillende identiteit bit-identiek;
  zonder windgevoeligheid verandert de winddruk de uitvoer niet (beide met een
  negatieve controle).
- Elke test is met een tijdelijke mutatie van de engine gecontroleerd (instant-
  start, verschil negeren, andere aanzet-gain, grovere tabel) en faalt daarbij
  op de juiste plek; de mutaties zijn teruggedraaid.

### Hauptwerk-import: de niveaus van de set worden toegepast
- De importer las het volumeniveau van de maker niet en liet elke set op 0 dB
  spelen. Nu wordt `AudioOut_AmplitudeLevelAdjustDecibels` (het niveau van het
  hele orgel; ook in gecomprimeerde definities leesbaar) en, waar de definitie
  leesbaar is, `AmpLvl_LevelAdjustDecibels` per pijplaag toegepast. Makers
  stellen daarmee in dat sets ongeveer even hard klinken: de waarden in de
  geteste sets lopen van +5 tot −20 dB, dus tussen sets zat tot 25 dB verschil.
  Een tremulantlaag krijgt het niveau van de droge laag van dezelfde pijp.
- In een gecomprimeerde definitie is het niveau per pijplaag een letter die per
  set anders is en niet betrouwbaar aan dit veld te koppelen valt; daar geldt
  alleen het niveau van het hele orgel. Het importverslag zegt dat.
- Instelbaar per orgel (zie "Gedrag van de set, per orgel"): Instellingen →
  "Niveaus van de set toepassen"; werkt na het opnieuw laden van het orgel. Uit =
  alles op 0 dB zoals tot en met 0.9.50. Een waarde buiten ±40 dB wordt begrensd, een onleesbare genegeerd.
  Het importverslag meldt wat er is toegepast, of wat niet is toegepast als de
  instelling uitstaat. CODM-definities hebben dit veld niet en blijven gelijk.
- Orgels die al instellingen hadden houden het oude gedrag (uit), dus wie het
  hoofdvolume per orgel had bijgesteld hoort niets anders; nieuw geïnstalleerde
  orgels krijgen de niveaus van de set standaard.

### Importdiagnose: ongelezen velden en controlelijsten (achter een schakelaar)
- Het importverslag van een Hauptwerk-definitie kan nu laten zien wat de
  importer **niet** las: per `Tabel.Veld` hoeveel rijen een waarde hebben
  waar niets naar heeft gekeken (met aantal verschillende waarden en een paar
  voorbeelden), en welke tabellen in het bestand helemaal niet gelezen zijn.
  De getekende console-tabellen (beeldsets, schermpagina's) blijven bewust
  buiten die lijst. Onbekende tabellen geven een melding, nooit een fout.
- Daarnaast zeven controlelijsten, elk apart: verwijzingen naar ontbrekende
  ID's, registers zonder rangen, registers zonder pijpen, ontbrekende
  samplebestanden, zwelkasten zonder pijpen, tremulanten met diepte nul en
  toonhoogtes buiten bereik. Elke lijst meldt ook hoeveel rijen of bestanden
  ze bekeken heeft, zodat "geen bevindingen" te onderscheiden is van "niets te
  beoordelen". De tremulantdiepte komt uit `TremulantWaveformPipe`; waar die
  velden niet herkenbaar zijn (gecomprimeerde definities) staat de tremulant in
  een eigen lijst "niet te controleren" in plaats van als goed.
- Standaard uit: de diagnose kost laadtijd en geheugen en verandert niets aan
  het geladen orgel (bewaakt met een test). Aanzetten kan met de
  omgevingsvariabele `JM_ORGUE_DIAGNOSE=1` of in de test-API met
  `POST /settings/import_diagnose?on=1`; het resultaat staat dan in het veld
  `diagnose` van `GET /import/report`. Het voorbeeldprogramma
  `cargo run --release -p vpo-sampler --example import_diagnose -- <map>`
  doorloopt een hele map met sets en maakt een samenvatting over alle sets.
- Technisch: `FieldMap` is nu een eigen type dat opgevraagde, niet-lege
  velden meldt aan de diagnose; zonder lopende diagnose kost dat één
  vergelijking per rij. Niets hiervan zit in de audio-callback.

### WAV-markers lezen is begrensd en loopt niet meer scheef
- `read_wav_markers` las de `smpl`- en `cue `-chunk volledig in het geheugen
  met een grootte uit de bestandskop. Een corrupt bestand kon daarmee tot 4 GB
  laten reserveren. Nu geldt een bovengrens van 1 MiB (echte chunks zijn
  enkele kilobytes); een grotere chunk wordt overgeslagen en de chunks
  erna worden gewoon gelezen.
- Bij een `smpl`- of `cue `-chunk met een oneven grootte werd de
  padding-byte niet overgeslagen, waardoor de volgende chunkkop scheef werd
  gelezen. Dat gebeurt nu wel. Drie nieuwe tests dekken een te grote chunk, een
  corrupte grootte en oneven chunks.

### Sampleset-download loopt niet meer vast en is te annuleren
- Het downloaden van een sampleset had geen time-out: viel de verbinding
  stil, dan bleef de voortgang eindeloos op hetzelfde percentage staan. Nu
  geldt 20 seconden voor het opzetten van de verbinding en 45 seconden zonder
  ontvangen gegevens; er is bewust geen totale tijdsgrens, want een grote set
  mag lang duren zolang er data binnenkomt. Bij een time-out volgt een heldere
  melding.
- Na het downloaden wordt gecontroleerd dat het aantal ontvangen bytes gelijk
  is aan wat de server meldde (`Content-Length`); een afgebroken of
  onvolledige download geeft een duidelijke foutmelding in plaats van een
  onleesbare zip.
- Een lopende download is nu te annuleren, ook tijdens het uitpakken, met een
  knop Annuleren op de kaart van de set (zeven talen). De halve download
  wordt opgeruimd en er verschijnt geen foutmelding. De logica staat in de
  nieuwe module `sampleset_download.rs`, met tests tegen een kleine
  lokale server (volledig, afgebroken, stilgevallen, annuleren).

### Foute tekens in de bron hersteld
- In `library.rs` stond op twee plaatsen een los NUL-byte waar `\0` bedoeld
  was, waardoor de twee zoekvarianten voor de infomap van een Hauptwerk-set
  (`Images\Info\0` en `Images\OrganInfo\0`) nooit pasten en zoekprogramma's
  het bestand als binair zagen. Hersteld; een test bewaakt dat er geen
  NUL-byte meer in komt. De variant met schuine streep ving het tot nu toe op.
- In een test van de GrandOrgue-lezer stond in drie bestandsnamen
  `samples\048-c.wav` in een gewone tekst, waardoor `\0` een NUL-teken werd en
  de naam `48-c.wav` overbleef. De test slaagde toch, omdat het bestand nooit
  wordt geopend. Nu `samples\\048-c.wav`, en de test controleert voortaan het
  pad zelf.

### Tests en padcontrole gelijk op elk platform
- De padcontrole voor bestanden in een orgelmap (`veilig_pad`) werkt nu op
  elk platform hetzelfde: een backslash telt overal als scheidingsteken en
  een Windows-schijfletter (`C:`) wordt overal geweigerd. Op Linux en macOS
  glipte `..\x.wav` eerder door als gewone bestandsnaam.
- De bibliotheektest voor dubbele padnotaties is gesplitst: op Windows blijft
  hij gelijk, op Linux en macOS legt een eigen test vast dat alleen een
  identiek pad een duplicaat is. Beide tests falen daarmee niet meer op
  Linux en macOS.

## [0.9.50] - 2026-11-07

### Meer gratis samplesets vanuit de bibliotheek
- Onder **Meer samplesets** staan nu vier makers die sets gratis aanbieden:
  naast Piotr Grabowski en Sonus Paradisi ook Lars Palo (GrandOrgue-sets)
  en Augustine's Virtual Organs (Hauptwerk-sets). Elke knop opent de
  downloadpagina van de maker; JM-Orgue leest hun bestanden rechtstreeks in.

### Handleiding bijgewerkt naar 0.9.49, in zeven talen
- Alles wat sinds 0.9.16 is toegevoegd staat erin: het bibliotheekraster
  met pijlknoppen, de bronknoppen en de knop Handleiding, foto zoeken met
  Kerk/Plaats/Bouwer, de CODM-uitbreidingen (effectregisters, pistons,
  koppels, ingekorte definities), WavPack/FLAC, de annuleerknop bij het
  laden, de kopieerknop van de setzer, een nieuw stuk over het
  notatievenster (notenschrift, klavar, afdrukken als PDF, MIDI/MusicXML/
  SVG), opnameposities in het geheugen, de stemmingsregels, de kleurgroep
  per register, de zwelkast-standaarden, MIDI per apparaat, nieuwe
  sneltoetsen en extra rijen bij Problemen oplossen. De knopnamen volgen
  per taal letterlijk de teksten van het programma. De PDF's zijn opnieuw
  gemaakt; de knop Handleiding in de bibliotheek opent altijd de nieuwste.
- De CHANGELOG is aangevuld met 0.9.33 tot en met 0.9.49.

## [0.9.49] - 2026-11-07

### CODM: pistonbalk weg, effectregisters naar de Effectregisters-divisie
- De pistonbalk uit 0.9.48 is verwijderd. Shortcutpistons uit een Custom
  Organ-definitie wijzen altijd naar een bestaand register, koppel of
  tremulant, en die staan al als knop bij hun eigen werk; een eigen balk was
  een duplicaat. Het importverslag meldt per piston wat ermee gebeurd is.
- Een CODM-register met één pijp (cimbelster, vogelzang, een losse klokslag)
  komt bij het laden in de divisie Effectregisters als klikbare knop en niet
  meer op het klavier. Registers met meer pijpen blijven op het klavier, ook
  als de definitie er een vasthoud-piston op zet.
- Percussieve effectregisters spelen voorlopig als lus; een eenmalige
  afspeelstand volgt later. Het verslag meldt dat.

### Zwelkast gevoeliger onderaan
- De standaard afsnijfrequentie bij een gesloten zwelkast gaat van 800 naar
  1500 Hz. Bij 800 Hz deed het eerste stuk van de trede vooral iets met de
  klankkleur en nauwelijks met het volume, waardoor het leek alsof de trede
  onderaan niets deed en bovenaan ineens veel. De dB-schaal zelf (−20 dB bij
  dicht) is ongewijzigd en komt overeen met wat Hauptwerk doet.
- De ondergrens voor het minimale volume gaat van −30 naar −24 dB, zodat een
  dichte kast nog hoorbaar fond houdt.

## [0.9.48] - 2026-11-03

### Bibliotheekscherm met vast raster en pijlknoppen
- Het raster toont altijd acht tegels naast elkaar en drie rijen in beeld. Op
  een breed scherm betekent dat grotere, rustiger ogende tegels. Passen er
  meer orgels in dan in beeld, dan scrolt de lijst; rechts staan twee ronde
  pijlknoppen (omhoog, omlaag) van 56 beeldpunten, zodat ze op een
  aanraakscherm goed te raken zijn. Is er niets te scrollen, dan zijn de
  knoppen weg. Op smalle vensters valt het raster terug op het bestaande
  auto-fill, zodat tegels niet piepklein worden.

### Pistonbalk in de UI (teruggedraaid in 0.9.49)
- Shortcutpistons uit de set kregen een eigen rij ronde knoppen onder de
  koppelbalk, met vasthoud- en omschakelgedrag. In 0.9.49 weer verwijderd:
  de knoppen dupliceerden de bestaande register- en koppelknoppen.

## [0.9.47] - 2026-11-03

### Annuleerknop in het laadscherm
- Terwijl een orgel geladen wordt staat onder de ronddraaiende indicator een
  knop **Annuleren**. Druk je die vóór de audio-engine is omgezet, dan keert
  JM-Orgue terug naar het orgel dat al klonk, zonder iets te veranderen.
  Handig als je per ongeluk de verkeerde kaart aanklikte of als een grote set
  niet klinkt op dit apparaat. Zodra de audio-engine al bezig is, negeert de
  knop stilzwijgend: anders zou je tussen twee orgels blijven hangen.

## [0.9.46] - 2026-11-03

### Verslag over de veldafleiding van een compacte Hauptwerk-definitie
- Sommige Hauptwerk-orgeldefinities zijn "ingekort" opgeschreven: velden
  heten dan alleen `a`, `b`, `c` en hun betekenis moet uit het bestand zelf
  afgeleid worden. JM-Orgue meldt nu per import of die afleiding veilig is
  geweest. Een niet herkend identiteitsveld (bijvoorbeeld de ID van een
  register of pijp) komt als fout in het importverslag, want dan kunnen delen
  van het orgel stil of verkeerd geladen zijn. Een niet herkend bijstel-veld
  (stemmingsschema, actiecodes, release-grens) komt als waarschuwing: het
  orgel speelt wel, maar die bijstelling wordt niet toegepast. Gewone
  definities krijgen geen van deze meldingen.

## [0.9.45] - 2026-11-03

### MIDI-leren voor consoleknoppen bij CODM-orgels
- Consoleknoppen uit de definitie die een register, koppel of tremulant
  bedienen (een reversibele piston met bijvoorbeeld opschrift G/P) konden
  als eigen MIDI-doel in de lijst van MIDI-koppelingen worden gekozen. Sinds
  0.9.49 worden zulke pistons niet meer als apart object aangemaakt; leer de
  register- of koppelknop zelf in.

## [0.9.44] - 2026-11-03

### Koppels in Custom Organ-sets volgen de Hauptwerk-gids
- Een koppel verbindt het bronklavier met de windladen van het doel, niet met
  het klavier van het doel. Twee koppels achter elkaar (Zwelwerk→Hoofdwerk en
  Hoofdwerk→Pedaal) schakelen dus niet door: speel je een pedaaltoets, dan
  klinken Pedaal en Hoofdwerk, maar niet het Zwelwerk. GrandOrgue-sets
  blijven doorschakelen zoals ze altijd deden.

## [0.9.43] - 2026-11-03

### Beter bijstemmen van Hauptwerk-sets
- Sommige sets slaan de exacte toonhoogte van elke opname op in de
  orgeldefinitie zelf (niet in de WAV). Is die definitie in de ingekorte vorm
  geschreven, dan herkent JM-Orgue nu automatisch waar die toonhoogtes staan
  en gebruikt ze. Een opname die een halve toon te hoog of te laag is
  opgenomen wordt zo bij elke stemming correct bijgesteld, zonder dat je iets
  hoeft in te stellen. Hoorbaar bij sets waarvan één of enkele pijpen
  opvallend vals klonken, ook met "Pijpen automatisch bijstemmen" aan.

## [0.9.42] - 2026-11-03

### Hauptwerk Custom Organ-sets (CODM) veiliger laden
- Vóór het laden controleert JM-Orgue of alle samplepakketten aanwezig zijn.
  Ontbreekt er een, dan zie je welke (met naam) en hoeveel registers zouden
  klinken, en blijft het huidige orgel actief tot je kiest: de pakketmap
  zelf aanwijzen (wordt per orgel onthouden), gedeeltelijk laden of
  annuleren. Een gedeeltelijk geladen orgel krijgt een melding bovenin.
- **Importverslag**, per orgel opnieuw te openen: wat de definitie belooft en
  wat er geladen is, welke registers zijn overgeslagen en waarom, en waar
  JM-Orgue een benadering gebruikt. Een beschadigd bestand krijgt een
  begrijpelijke melding met regel en kolom; het vorige orgel blijft staan.
- **Juiste toonhoogte bij gedeelde opnamen:** registers die één opname voor
  veel toetsen gebruiken (zoals een klokkenspel) of de opname van een
  buurtoon lenen, klinken nu op de juiste toon.
- **Releases:** de release in het hoofdbestand begint bij de eerste marker,
  zoals in Hauptwerk; losse releasebestanden beginnen bij het begin. Korte,
  middellange en lange releases volgen de toetsduur.
- Kleine stemafwijking per pijp waar de definitie daarom vraagt, en
  schakelaargedrag uit de definitie: registers en koppels die standaard aan
  staan en schakelaars die niet in het setzergeheugen horen.
- Handleiding (zeven talen) en README bijgewerkt. GrandOrgue- en gewone
  Hauptwerk-sets laden en klinken ongewijzigd.

## [0.9.41] - 2026-11-03

### Boventonen bijstellen bij CODM-registers
- Een orgel in het CODM-formaat kan per register opgeven dat de hogere
  boventonen (vanaf de derde) een aantal decibel sterker of zachter moeten
  klinken. JM-Orgue past dit nu toe: de bijstelling wordt één keer over de
  opname gelegd op het moment van laden, niet tijdens het spelen, zodat de
  weergave onbelast blijft. Registers zonder deze opgave en sets in andere
  formaten blijven onveranderd.

## [0.9.40] - 2026-11-02

### Zwevende registers zuiver
- Een register dat als zwevend wordt herkend (Vox coelestis, Voix céleste)
  houdt voortaan alleen afwijkingen die bij een zweving passen (tot 50 cent).
  Pijpen die de opname van een buurtoon gebruiken, worden nu naar hun juiste
  toon gestemd; voorheen klonken zulke noten een halve tot hele toon ernaast.

### Lange nagalm bij releases met tijdgrens
- Heeft een sampleset alleen releases voor korte noten (bijvoorbeeld tot 150,
  300 of 600 ms), dan krijgt een lang aangehouden noot nu de volle nagalm uit
  de opname zelf, zoals in GrandOrgue.

## [0.9.39] - 2026-11-02

### Hauptwerk Custom Organ-definities (CODM) worden gelezen
- Orgels die met de Custom Organ Design Module van Hauptwerk zijn
  samengesteld (`*.CustomOrgan_Hauptwerk_xml`) worden nu geladen. Registers,
  rangen, koppels, zwelkasten en tremulanten worden uit de definitie
  opgebouwd; per rang klinkt elke pijp, ook wanneer pijpen dezelfde opname
  delen. Releases voor korte, middellange en lange noten worden meegenomen.
- Ontbrekende samplepakketten worden met naam gemeld, met de plek waar ze
  horen te staan.
- **Unison Off werkt:** zet het eigen klavier op gelijke toon uit, terwijl
  octaafkoppels en koppels naar andere klavieren blijven werken. Geldt voor
  CODM- en GrandOrgue-definities.
- Melodie- en baskoppels uit de orgeldefinitie gedragen zich als echte
  solokoppels (alleen de hoogste of laagste noot).

## [0.9.38] - 2026-11-02

### Online een foto zoeken: velden Kerk, Plaats en Bouwer
- Het zoekvenster toont nu de velden **Kerk**, **Plaats** en **Bouwer**,
  vooraf ingevuld uit de orgeldefinitie en de meegeleverde informatie. Pas ze
  aan en druk op Zoek; het vrije zoekveld blijft eronder beschikbaar.
- Betere zoekgegevens uit de set: opvulwaarden zoals "[Generated by …]",
  "N/A" en "Unknown" worden genegeerd; toevoegingen als "demo", "extended",
  "surround" en versienummers verdwijnen uit de zoekterm. Staat het
  kerkgebouw in het locatieveld, dan wordt dat de kerk en komt de plaats uit
  de naam. Een plaats die in de naam staat ("… of <stad>", "… de <stad>")
  wordt herkend; een straatnaam wordt niet meer als plaats gebruikt.
- Kerknaam uit de info-tekst: alleen nog een echte naam, geen beschrijvende
  zin.

## [0.9.37] - 2026-10-31

### Voetmaten in registernamen
- Een kale voetmaat achter de naam (bijv. "Fifteenth 2" of "Nasard 2 2/3")
  en de Franse aanduiding "P." (pieds, bijv. "Bourdon 16 P.") komen nu als
  voetmaat onder de knop en verdwijnen uit de naam. Mengwerken houden hun
  aantal koren.
- Klavecimbels: registers die alleen naar hun voetmaat heten ("4", "8-I",
  "8-II") tonen de juiste voetmaat.
- Tertsen met een samengestelde voetmaat tonen 3 1/5' in plaats van 3.2'.

## [0.9.36] - 2026-10-31

### WavPack-samplesets laden sneller
- Bij het laden wordt alleen nog het begin van elke opname uitgepakt in
  plaats van het hele bestand. Een set met ruim 4400 WavPack-bestanden laadt
  in 6 in plaats van 16 seconden. De klank is ongewijzigd.

## [0.9.35] - 2026-10-31

### WavPack-samples worden gelezen
- Veel GrandOrgue-samplesets gebruiken WavPack-compressie (de bestanden
  heten vaak gewoon .wav). Die sets gaven tot nu toe geen geluid; ze laden en
  klinken nu, inclusief looppunten en releases uit de originele opnames.
- De melding over WavPack verschijnt alleen nog als een bestand echt niet te
  lezen is (bijvoorbeeld een hybride of meerkanaals WavPack-bestand).

## [0.9.34] - 2026-10-31

### Opnameposities: alleen de aangevinkte posities laden
- Orgels met meerdere opnameposities laden nu alleen de aangevinkte
  posities. Voorheen werden bij de eerste keer laden na het opstarten toch
  alle posities geladen, ook als je dat had uitgezet. Bij een grote
  surround-set met alleen front: ongeveer 45 % minder geheugen en drie keer
  sneller geladen.
- "Alle posities in het geheugen houden" staat voortaan standaard uit, en
  wordt alleen nog uitgevoerd als alle posities samen ruim in het geheugen
  passen.
- Registernamen: twee fouten uit 0.9.33 hersteld: een samengestelde voetmaat
  midden in de naam (bijv. Ters 1 3/5' Bas) en een divisieletter die voor de
  naam bleef staan.

## [0.9.33] - 2026-10-31

### Importerfixes na een test met tientallen gratis samplesets
- Oud GrandOrgue-formaat (1.x) met opmerkingen achter de waarden gaf 0
  registers; die orgels laden nu volledig.
- Voetmaten als `16FT`, `feet` of midden in de naam komen nu juist onder de
  registerknop (16') en verdwijnen uit de naam.
- Registernamen die als bestandsnaam geschreven zijn (`1-P_Subbass16-1`,
  `051 GT: Chimes`, underscores) worden netjes opgeschoond.

## [0.9.32] - 2026-10-31

### Mengen van de stemmen tot bijna twee keer zo licht — geen kraakpieken meer bij vol werk
- **Nieuwe mengkern.** Voor elke klinkende pijp werd per meetpunt opnieuw
  uitgezocht waar en hoe er gelezen moest worden (opname, looppunten, lengte,
  overgang bij de loopnaad), ook al verandert dat binnen een audioblok niet. Dat
  gebeurt nu één keer per blok. De klank is exact dezelfde (getest: identiek tot
  op het laatste bit, voor alle soorten opnamen en loops), maar het mengen kost
  bij ~1000 stemmen ongeveer 40% minder rekenwerk, in de praktijk nog meer.
- **Geen geheugenschuiven meer midden in het spel.** De lijst met klinkende
  stemmen en de lijst met geladen opnamen begonnen na het laden van een orgel
  leeg en moesten tijdens het eerste grote akkoord groeien — met een flinke
  hapering als gevolg. Ze krijgen nu vooraf genoeg ruimte.

Gemeten op een groot surround-orgel (bijna alle registers en koppels, ~1100
gelijktijdige stemmen, buffer van 10 ms): van 18–23 overschrijdingen per ~100
meetmomenten in 0.9.31 naar **geen enkele**; de zwaarste audioberekening
gebruikte 97% van de beschikbare tijd.

## [0.9.31] - 2026-10-31

### Minder kraken bij grote orgels — de echte oorzaken aangepakt
Na een grondige meting op een groot surround-orgel (per onderdeel van elke
audioberekening getimed, tijdens realistisch spel met akkoordwissels) bleken de
kraakpieken vooral van het laden van opnamen tijdens het spelen te komen, niet
van galm of klankcorrectie.

- **Laadwachtrij niet meer elke keer volledig gesorteerd.** Tijdens zwaar spel
  wachtten honderden opnamen op laden, en die lijst werd bij iedere
  audioberekening helemaal opnieuw gesorteerd — dat kostte soms meer dan de hele
  beschikbare tijd. Nu worden alleen de paar meest urgente eruit gepikt. Dit was
  de grootste losse oorzaak van de pieken.
- **Meer geheugen voor opnamen, afhankelijk van je computer.** Het geheugen voor
  volledig geladen opnamen was vast 1,5 GB; bij een groot orgel werden opnamen
  daardoor steeds weggegooid en meteen opnieuw geladen. Het plafond is nu 30% van
  het werkgeheugen (op een computer met 32 GB ongeveer 9,6 GB, met 8 GB blijft het
  1,5 GB).
- **Opnamen sneller inlezen.** Het volledig inlezen van een opname gaat nu in één
  keer in plaats van per meetpunt; het resultaat is exact hetzelfde.
- **Betere uitleg in het logboek.** Bij een zware audioberekening staat nu welk
  onderdeel uitliep (laden, aanslaan, voorbereiden of mengen) en hoe ver het
  laden achterloopt.

## [0.9.30] - 2026-10-30

### Minder kraken bij zware registraties
- Bij een bijna vol orgel (veel registers, koppels, surround) kon een enkele
  audioberekening net over zijn tijd gaan en kraken, terwijl het gemiddelde
  prima was. De oorzaak is het mengen van heel veel gelijktijdige stemmen. De
  app schakelt nu, uitsluitend op de momenten dat een berekening dreigt uit te
  lopen, over op een lichtere manier van tussenwaarden berekenen (ongeveer twee
  keer zo licht per stem). Zodra de drukte voorbij is, gaat hij vanzelf terug
  naar de volle kwaliteit. In normaal spel merk je er niets van; op de pieken
  verdwijnt het kraken. Op een test met ~1100 gelijktijdige stemmen zakte de
  belasting van rond of boven de limiet naar ruim eronder.
- De waarschuwing in het logboek vertelt nu ook wáár de tijd heen gaat (mengen
  van de stemmen versus de nabewerking zoals galm en klankcorrectie), en het
  advies sluit daarop aan. Zo is beter te zien welke knop (minder registers,
  grotere buffer, meer rekenkernen, of de galm) in een geval helpt.

## [0.9.29] - 2026-10-30

### Manuaalvolgorde volgt nu de klavieren
- Bij sommige orgeldefinities stonden de manualen in de verkeerde volgorde op
  het scherm (bijvoorbeeld I en II verwisseld), omdat JM-Orgue de volgorde uit
  de divisielijst van het bestand nam. Dat klopt niet altijd met de fysieke
  manualen. De volgorde en nummering komen nu uit de klavieren zelf ("1e
  manuaal", "2e manuaal", …), zodat de werken op het juiste manuaal en in de
  juiste volgorde staan. Lukt dat niet, dan blijft de oude volgorde behouden.

### Koppels beter leesbaar
- De koppelknoppen en de koppelbalk onderaan gebruiken nu dezelfde
  lettergrootte als de registers (en schalen mee met Sfeer & Layout). Op een
  aanraakscherm waren ze voorheen te klein.

### Registerkleuren: betere herkenning en handmatig bij te stellen
- Een cornet/cornetto op een aliquoot-voetmaat (zoals 2 2/3') op een manuaal
  wordt nu als aliquoot/vulstem getoond in plaats van als tongwerk.
- Nieuw: in de registersortering (Instellingen → Weergave) kun je per register
  de kleurgroep handmatig kiezen (grondstem, vulstem of tongwerk) wanneer de
  automatische herkenning op jouw orgel een enkel register anders inkleurt dan
  gewenst. Dit is puur visueel; de klank verandert niet. Per orgel bewaard.

### Registersortering duidelijker
- De knop om naar de oorspronkelijke volgorde terug te keren heet nu
  "Origineel" (met uitleg), zodat helder is dat hij de volgorde uit het
  orgelbestand herstelt. De volledige registerlijst per werk staat, zoals
  voorheen, in Instellingen → Weergave → Registersortering.

## [0.9.28] - 2026-10-29

### Minder kraken bij een hoge polyfonie-instelling
- Zet je de polyfonie-kap heel hoog, dan kon het geluid gaan kraken ook zonder
  dat er veel registers getrokken waren. De oorzaak waren uitstervende release-
  staarten (de nagalm per losgelaten toets) die zich op een natte set ongeremd
  opstapelden: hun begrenzing liep mee met de kap en verdween dus bij een hoge
  instelling. De begrenzing van die staarten staat nu los van de polyfonie-kap.
  Je kunt dus veel noten tegelijk blijven aanslaan, terwijl de nagalm-staarten
  altijd netjes begrensd blijven en het geluid helder blijft.

### Klavier inleren: waarschuwing bij een te smal bereik
- Druk je bij het inleren van een klavierbereik twee toetsen in die te dicht bij
  elkaar liggen, dan waarschuwt de app nu in plaats van een bereik van slechts
  een paar toetsen in te stellen (waardoor er maar enkele toetsen klinken). Druk
  eerst de laagste toets van het klavier en daarna de hoogste.

## [0.9.27] - 2026-10-26

### Setzer: combinatie kopiëren
- Je kunt nu een opgeslagen combinatie naar een andere kopiëren met de nieuwe
  kopieerknop in de setzerbalk. Roep de combinatie op, druk op de kopieerknop,
  kies met de blokknoppen (+10/−10) en een cijfer het doel, en de combinatie
  wordt daarheen gekopieerd. Dit werkt ook over een blokgrens heen, bijvoorbeeld
  van 9 naar 10. De live registratie blijft ongemoeid.

## [0.9.26] - 2026-10-24

### MIDI: invoerapparaten onderscheiden, ook op hetzelfde kanaal
- Je kunt nu per MIDI-invoerapparaat een vast kanaal kiezen (Instellingen →
  MIDI-invoer). Klavieren die allemaal op kanaal 1 zenden, bedienen zo toch
  verschillende werken, zonder dat je elke sessie handmatig kanalen hoeft te
  herstellen. Staat een apparaat op "Standaard", dan verandert er niets.

### Sfeer & Layout: vaste kleuren volgen nu de sfeer
- De groene zwelkast-hover, de gele gloed om een actief register en enkele rode
  foutmeldingen waren vaste kleuren. Ze volgen nu de gekozen sfeer.

### MIDI leren: één-toets-inleerknoppen ook via Bluetooth
- De inleerknoppen die op één toets reageren, zoals "Leer" per balk in het
  notatievenster, luisteren nu ook naar een Bluetooth-MIDI-klavier.

## [0.9.25] - 2026-10-24

### Sfeer & Layout: duidelijkere kleurinstellingen
- Alle kleuren voor registerknoppen staan nu bij elkaar in één groep
  (buitenvlak, registerplaatje, registernaam en voetmaat, voor aan en uit), met
  een korte uitleg per groep. De benamingen zijn concreter gemaakt en in alle
  zeven talen doorgevoerd, bijvoorbeeld "Registernaam: aan/uit" en "Voetmaat:
  aan/uit", en "Namen op klavierbalken", "JM-Orgue-logo", "Zwelkastindicator".
- De lettergewichten heten nu Normaal, Medium, Halfvet en Vet (de waarden 400,
  500, 600 en 700 blijven gelijk).
- Twee kleurkiezers zonder zichtbaar effect zijn verborgen; bestaande
  opgeslagen sferen blijven volledig werken.
- Opgelost: na het verwijderen van een actieve eigen sfeer werd ten onrechte
  "Basis" als actief getoond terwijl kleuren, lettertype en achtergrond bleven
  staan. De status is nu "aangepast", het uiterlijk blijft behouden.

## [0.9.24] - 2026-10-24

### Toonhoogte: tremulant-opnamen volgen de toonhoogte uit de definitie
- De tremulantvariant van een pijp is een eigen opname. Bij het hertemperen
  gebruikte die tot nu toe de toonhoogte uit de WAV-koptekst in plaats van de
  waarde die de orgeldefinitie opgeeft. Voor opnamen waar die twee verschillen,
  vooral geleende of vervangende tremulant-samples, klonk de noot met tremulant
  aan daardoor vals ten opzichte van dezelfde noot zonder tremulant, in enkele
  gevallen tot zo'n zeventig cent. De tremulantvariant gebruikt nu haar eigen
  opgegeven toonhoogte, net als de droge opname. GrandOrgue-sets (zonder een
  toonhoogte per opname) blijven ongewijzigd.

## [0.9.23] - 2026-10-24

### Toonhoogte: sets zonder originele orgeltoonhoogte spelen altijd op de doeltoon
- Hauptwerk-sets die opgeven **niet** op de originele orgeltoonhoogte te spelen
  (`AudioEngine_EnablePlayingAtOriginalOrganPitch = N`) en geen originele
  toonhoogte per pijp leveren, speelden in de stand **Origineel met bijstemmen
  uit** een geleende of vervangende opname op de ruwe bestandstoon. Twee toetsen
  die dezelfde opname delen — de ene leent de opname van de andere — klonken
  daardoor identiek in plaats van een halve toon uit elkaar. Zulke sets hebben
  geen originele toon om op terug te vallen en spelen nu altijd op hun berekende
  (getempereerde) doeltoon, los van de bijstemknop. De importer leest de vlag nu.
- GrandOrgue-sets en Hauptwerk-sets mét een originele toonhoogte blijven in
  "Origineel" ongewijzigd op hun opnametoon spelen.

## [0.9.22] - 2026-10-24

### Noteren: rechts, links en pedaal op drie MIDI-kanalen tegelijk
- Elke balk heeft nu een eigen **MIDI-kanaal** met een inleerknop ("Leer":
  speel één toets). Een inkomende noot gaat eerst naar de balk met dat
  kanaal, dan naar de balk waaraan het werk van dat kanaal is toegewezen,
  en pas daarna naar de actieve balk. Wie rechts, links en pedaal op drie
  kanalen speelt, krijgt ze zo tegelijk op drie balken, zonder eerst per
  werk een kanaal te hoeven inleren. Instelbaar in de wizard "Nieuw stuk"
  en op het tabblad Balken & stemmen.
- Tijdens opnemen en stapinvoer toont de statusregel welke balk op welk
  kanaal vangt ("Rechts ← kan. 1 · Links ← kan. 2 · Pedaal ← kan. 3"), met
  een waarschuwing bij een balk die niets vangt of twee balken op hetzelfde
  kanaal.
- **Stapinvoer: dezelfde noot op twee kanalen was één noot.** Toetsen werden
  alleen op toonhoogte bijgehouden; c' met rechts én links werd één c', en
  het akkoord werd al vastgelegd zodra één van beide losliet. Nu tellen
  kanaal én toonhoogte, en volgt de stapinvoer dezelfde balk-routering als
  de live-opname.
- MIDI-export gebruikt het balk-kanaal voor noten zonder bronkanaal
  (stapinvoer, muisklik).

## [0.9.21] - 2026-10-23

### Mechaniek-opnamen verschijnen niet meer als register
- Samplesets van Binauralpipes zetten de aanslag- en loslaatklikken van
  elk klavier als "Traktur*-registers" ("TrakturI Attack", "TrakturP
  Release"). Die horen bij de toetsmechaniek-klik aan/uit (0.7.102), niet
  op de registerbalk. Ze worden nu overgeslagen, zoals andere mechaniek-
  en ruis-opnamen al deden.

## [0.9.20] - 2026-10-23

### Duidelijke melding bij WavPack- of FLAC-samplesets
- Een GrandOrgue-set die WavPack of FLAC gebruikt in plaats van onverpakte
  WAV werd stil geladen: duizenden "Not a valid WAV file"-regels in het log
  en pijpen die niet klonken, zonder uitleg. JM-Orgue meldt nu één keer per
  set welk formaat is overgeslagen en hoeveel bestanden, als wegklikbare
  balk ("Deze sampleset gebruikt WavPack-compressie. JM-Orgue leest alleen
  onverpakte WAV; N bestanden overgeslagen"). WavPack-ondersteuning komt
  nog niet, maar nu is in één oogopslag duidelijk waarom pijpen stil zijn.

### Interne register-ID verdwijnt uit meer registernamen
- Namen als "2119_TrompetDisc" worden nu altijd gestript naar
  "TrompetDisc", ook wanneer het prefix niet exact overeenkomt met het
  eigen interne ID van het register (zoals in sets van Augustine's V.O.).
  Voorheen bleef het nummer soms voor de registerknop staan.

## [0.9.19] - 2026-10-23

### Sets zonder motor-opname klinken weer
- Een orgel zonder motor-opname (veel GrandOrgue-sets) startte met de motor
  uit en bleef na het laden helemaal stil: noten werden genegeerd zonder
  melding. De motor start nu bij elk nieuw orgel aan; bij een herlaad van
  hetzelfde orgel blijft de stand van de organist behouden.

## [0.9.18] - 2026-10-23

### Extra koppels blijven na herstart bruikbaar
- Bijgeschakelde extra koppels (melodiekoppel, 16′- en 4′-koppels, …)
  stonden na een herstart wel aangevinkt in de lijst, maar ontbraken op de
  koppelbalk en deden niets tot je ze opnieuw aanzette. Bij het laden van
  het orgel werd de herstelde koppellijst overschreven door de lijst van
  vóór het herstel. Nu blijven ze staan en werken ze meteen.

### Registernamen
- Staat er een voetmaat met voetteken in de registernaam ("Contrabass 16'",
  "Quinta 5 1/3'"), dan toont de knop die voetmaat, ook als de definitie de
  rang anders noteert. Voorheen kon er "Contrabass 16'" met "8'" eronder
  staan. Een klein verschil (historische schrijfwijze, "Quint 3'" voor een
  kwint op 2 2/3') laat de precieze voetmaat staan.
- Een registernaam die begint met het eigen interne nummer van het register
  ("2001_Contrabass") wordt zonder dat nummer getoond.
- Een voetmaat die aan de naam vastzit ("Principal8") verdwijnt uit de naam;
  hij staat al onder de knop.
- Koppels op gelijke toon krijgen geen "8" meer achter de naam
  ("Grt. Ped.8" → "Grt. Ped.").

### Gecomprimeerde Hauptwerk-definities
- **Octaafkoppels klinken op de juiste octaaf.** Bij gecomprimeerde
  definities kwam de octaafverschuiving van koppels niet door, waardoor
  16′- en 4′-koppels op gelijke toon klonken.
- **Transmissies op de juiste hoogte.** Een register dat de pijpen van een
  ander register een octaaf of kwint hoger aanspreekt (een pedaal-Bourdon 8′
  uit de Bourdon 16′ van het manuaal) klonk op de hoogte van de bron.
- **Koppels herkend bij sets met weinig koppels**, en op het juiste klavier.
- **Geen klikgeluiden meer als register of als extra pijplaag.** Hulpregisters
  voor het geluid van koppel- en tremulantschakelaars, het toetsgeluid en het
  aan-/uitgeluid van registers worden niet meer als registerknop getoond en
  klinken niet meer mee bij het spelen.
- Een divisie zonder één speelbaar register en zonder koppels (bijvoorbeeld
  een apart klavier waarop alleen het motorgeluid hangt) wordt niet meer als
  lege klavierkolom getoond. Het motorgeluid blijft gewoon werken.

## [0.9.17] - 2026-10-21

### Stemming: wat de orgeldefinitie opgeeft gaat voor
- **Zwevende registers met een opgegeven afwijking** (Unda maris, Voix
  céleste, Voce umana …) klinken bij bijstemmen nu op het temperament plus
  de afwijking die de definitie noemt, in plaats van op de toonhoogte van
  de opname. Tot nu toe raakte die opgave onderweg kwijt en besliste de
  registernaam; daardoor bleef de opname-afwijking (vaak 40–55 cent) staan.
  - Hauptwerk: stemmingscode 3 (afwijking in cents) en code 1 (precies op
    het temperament) worden nu gelezen; code 4 (percentage) werkt als
    voorheen. Andere codes blijven ongemoeid.
  - GrandOrgue: een opgegeven PitchCorrection telt als opdracht, ook als
    hij 0 is. PitchTuning (stand Origineel) en PitchCorrection (bijstemmen)
    houden elk hun eigen betekenis; bij bijstemmen komt PitchCorrection niet
    meer bovenop de opname-afwijking.
  - Zegt de definitie niets, dan houdt een zwevend register zoals voorheen
    zijn opgenomen zweving.
- **Vervangen opnamen** blijven op hun originele pijptoon in de stand
  Origineel, nu ook als de definitie de toonhoogte van de opname aan het
  WAV-bestand overlaat.
- Het logboek noemt bij elke stemmingswissel beide schakelaars
  (temperament en automatisch bijstemmen) plus de effectieve stand.
- Test-API: `POST /settings/auto_retune?on=0|1`; `GET /tuning` geeft ook
  `auto_retune` en `effective_retune`.

## [0.9.16] - 2026-10-20

### Voicing: hele register in één klap

- Nieuwe knop **Pas toe op alle pijpen** in het voicing-paneel. Zet
  elke pijp van het geselecteerde register in één keer op de huidige
  volume- en stemmingsschuif, zodat een register-brede trim (bv.
  "Prestant 8 overal 1 dB zachter") niet meer 61 keer handwerk vraagt.

## [0.9.15] - 2026-10-20

### REST-API gepubliceerd onder /api/…
- Elk endpoint van de HTTP-API bestaat nu óók onder een `/api/`-prefix,
  als canoniek pad voor scripts, dashboards, stream-decks en MCP-/AI-
  tools. Beide vormen werken: `/api/health` naast `/health`,
  `/api/stops/{id}/toggle` naast `/stops/{id}/toggle`.
- De API heeft twee ingangen: lokaal zonder token (test-API, loopback)
  en over het netwerk met token (afstandsbediening, 0.0.0.0, token
  verplicht in pad of header). Allebei bedienbaar via `/api/…`.
- Documentatie uitgebreid: `VirtualPipeOrgan/docs/TEST_API.md` beschrijft
  nu de hele API, de twee ingangen, token-rotatie en concrete Python-
  rooktest.

## [0.9.14] - 2026-10-20

### Scala-bestand (.scl) laden als eigen stemming
- Nieuwe knop "Scala-bestand laden…" naast "Eigen stemming" bij
  Instellingen → Klank → Stemming. Scala is het wereldwijde formaat
  voor historische en microtonale stemmingen (Huygens-Fokker-stichting,
  Manuel Op de Coul); bijna elke moderne stem-toepassing kan ze lezen
  of exporteren. Vanaf nu ook JM-Orgue.
- Ondersteunt breuken (3/2, 81/64), cent-waarden en gemengde regels,
  met commentaren (!) en lege regels. Alleen 12 toonhoogten per octaaf
  (geweigerd met nette melding bij 24 of 31). A wordt automatisch als
  referentie-noot gezet, in lijn met de bestaande stemmingen. Een
  tweede keer dezelfde naam laden vervangt het bestaande item in
  plaats van er een duplicaat bij te zetten.
- Zelf-testende parser (`ui/src/lib/scala.js`): zes testgevallen voor
  cent/ratio-regels, komma-decimaal, commentaar, aantal-check en
  rotte breuken.

### Toegankelijkheid eerste ronde
- Zichtbare focus-ring (goudkleur) wanneer je met Tab door de app
  loopt — op registers, setzerbalk, zweltrede-leds en elke knop.
  Alleen bij toetsenbord-navigatie zichtbaar; muisgebruikers merken
  er niets van.
- Screen reader kan nu de speeltafel voorlezen: elk werk is een
  `group` met zijn naam en het aantal registers; de zweltrede-leds
  een `group` met de huidige stand in procent; elk register houdt zijn
  bestaande `aria-pressed` ja/nee.
- Setzerbalk krijgt `role="toolbar"` en elke knop een `aria-label` met
  preset-nummer, geheugen-niveau of "SET-modus actief" — plus
  `aria-pressed` zodat de screen reader de huidige stand voorleest.

## [0.9.13] - 2026-10-20

### Computertoetsenbord bereikt het hele klavier
- De letters Z t/m M en Q t/m I speelden al twee octaven; Shift verschuift
  nu alle noten een octaaf omhoog, Alt een octaaf omlaag (combinaties
  mogen). Zo haal je zonder MIDI-klavier ook de pedaalbas en de hoge
  discant. Het losraken van een toets kiest de noot die was aangeslagen,
  dus veranderen van modifier geeft geen hanger.

### Waarschuwing als een orgel niet in het geheugen past
- De app vergelijkt de preload-schatting van alle gekozen opnameposities
  met het beschikbare RAM. Past het niet in de helft, dan staat na het
  laden alleen de dichtstbijzijnde positie aan (bestaand gedrag), maar nu
  met een nette melding bovenin die het aantal MB noemt en vertelt waar
  je de keuze aanpast. Komt het dichtbij het plafond maar heb je zelf
  vinkjes gezet, dan krijg je dezelfde ruimte-krap-melding zonder dat de
  app iets wijzigt.

### Test-API gedocumenteerd + /health
- Nieuwe pagina `VirtualPipeOrgan/docs/TEST_API.md` beschrijft de hele
  HTTP-API die het programma op poort 8765 kan openen voor rooktests,
  dashboards en MCP-/AI-tools. Nieuwe `GET /health` levert één compacte
  JSON-regel met de versie, het geladen orgel, de belastingmeter en de
  MIDI-stand — handig voor monitoring zonder de hele `/status` op te
  halen.

### Marketing
- README-vergelijking JM-Orgue naast Hauptwerk Advanced en Sweelinq
  (prijs, dongle, platforms, taal, licentie); extra rij in de
  functieoverzicht-tabel voor afstandsbediening, hoofdtelefoon-EQ en
  MIDI-leren overal.

## [0.9.12] - 2026-10-19

### Doorlopend klavier stopt op het deelpunt van bas en discant
- Een gedeeld register (Trompet 8 B/D, Cornet D, Mixtuur Bas …) bestaat
  uit twee halve registers die elkaar op het deelpunt raken. Het
  doorlopende klavier trok tot nu toe élk register aan beide kanten
  door — dus ook de bashelft bóven het deelpunt en de discanthelft
  erónder: een discant-Cornet klonk opeens in de bas, en met beide
  helften getrokken klonken rond het deelpunt twee pijpen tegelijk. Nu
  loopt een bashelft niet naar boven door en een discanthelft niet naar
  beneden; aan de uiteinden van het klavier (discant bovenin, bas
  onderin) wél, net als een heel register.
- Herkenning op de naam (Bas/Disc/B/D/dessus/treble/Diskant …, dezelfde
  lijst als de crescendo-walze) én op het paar: twee registers met
  dezelfde naam en voetmaat waarvan de een boven de ander begint. Een
  zwevende stem die pas bij g begint loopt zoals sinds 0.8.4 aan beide
  kanten door.
- Eén pijpkeuze voor de hele notenroute (`pijp_voor_register`): NoteOn,
  NoteOff, koppels, registratieherstel en test-API komen altijd op
  dezelfde pijp uit. Tooltip van de instelling uitgebreid in zeven talen.

- Ook zonder aanduiding: een register dat op of boven c' begint terwijl
  de rest van het klavier lager begint (Cornet, Sesquialter — in vier van
  de tien geteste sets zonder "D") is een discant; een register dat laag
  begint en rond b/c' eindigt een bas. Het pedaal blijft erbuiten: "Sub
  Bass" en "Principal Bass" zijn hele registers. Zit er een gat tussen de
  helften, dan vult de bashelft dat gat. Herkent ook ß, Italiaans en
  Spaans (Bassi/Soprani, Bajos/Tiples, MI/MD) en Frans vooraan ("Basse
  de Trompette", "Dessus de Cornet").
- Het UI-klavier (computertoetsen) en het notatievoorbeeld kiezen de pijp
  nu via dezelfde route als MIDI. Tot nu toe rekenden ze vanaf de eerste
  toets van het manuaal, waardoor een discanthelft vanaf c' twee octaven
  te hoog of helemaal niet klonk.

### Melodie- en baskoppel als echte solo-koppel
- De gegenereerde melodiekoppels koppelden een klavier aan zichzelf en
  deden dus niets hoorbaars. Nu koppelt "Melodie Hoofdwerk + Nevenwerk"
  de hoogste ingedrukte toets van het Hoofdwerk naar de registers van
  het Nevenwerk (per klavierpaar). De baskoppel speelt de laagste toets
  van een manuaal op het pedaal.
- Solo-gedrag: wordt een hogere toets ingedrukt, dan zwijgt de vorige
  solo-noot op het gekoppelde klavier; laat je de hoogste los, dan neemt
  de volgende toets het over. Voor de baskoppel hetzelfde met de laagste.
  Tot nu toe klonken alle ooit-gekoppelde noten door tot je ze losliet.
- Wie een oude "Melodie Hoofdwerk" (naar zichzelf) had bijgeschakeld,
  vinkt in Routing → Koppels erbij het nieuwe paar aan.
- De NoteOn/NoteOff-telling per pijp blijft ook in balans bij dezelfde
  toets op twee kanalen van één klavier, een dubbele NoteOff van de
  controller, een NoteOff na een paniekstop, en een binnenstem die wordt
  losgelaten terwijl de andere hand diezelfde noot direct speelt.

### T.A. (Tongwerken Af) werkt direct
- T.A. deed pas iets bij de volgende aanslag. Aanzetten laat nu de
  klinkende tongwerken van die divisie meteen los; uitzetten laat de
  getrokken tongwerken weer klinken op de ingedrukte toetsen — direct en
  via de actieve koppels.
- Een tongwerk dat onder T.A. wordt getrokken klonk via een koppel vanaf
  een ander klavier tóch; nu via geen enkele route. Een crescendotrap die
  T.A. uitzet en tegelijk een tongwerk bijtrekt, start dat tongwerk één
  keer (was twee keer: hanger bij loslaten).

### Extra koppel meteen zichtbaar
- Een koppel die je onder Routing → Koppels erbij aanvinkt, verschijnt nu
  ook meteen op de koppelbalk; tot nu toe moest je hem daarna nog apart
  zichtbaar maken.

### Tests
- Veertien nieuwe tests: richting per kant, helft uit de naam (28 namen
  in zeven talen), deelpunt bij benoemde en onbenoemde paren, gat tussen
  de helften, bereikregel voor bas en discant, pedaal, zwevende stem,
  losse discanthelft, melodiekoppels per paar, T.A. live.

## [0.9.11] - 2026-10-19

### Tremulantknop op het extra scherm werkt weer
- Op een extra registerscherm reageerde de tremulantknop niet: de klik
  zette de stand lokaal, maar het paneel vroeg de motor-engine daarna
  niet om een verse stand terug. Het paneel haalt die nu op én meldt
  de wijziging aan het hoofdscherm, zodat beide schermen in sync
  blijven.

### Motorsleutel per scherm aan te zetten
- De motorsleutel stond alleen op het hoofdscherm — bedoeld als één
  sleutel per orgel, zoals in het echt. Maar zonder motor klinkt het
  orgel niet, en op een opstelling waar het hoofdscherm buiten
  handbereik hangt is dat lastig. In het indelingsmenu van een extra
  scherm staat nu een knop "Motorsleutel tonen", per orgel per scherm
  te onthouden; standaard uit. Het hoofdscherm toont de sleutel
  altijd.

## [0.8.98] - 2026-10-19

### Dubbele registerklik weg
- Een sampleset met eigen registerklik-opnamen (schakelnetwerk) liet elke
  wissel twee keer klinken: eenmaal bij pointerdown en nog eens vanuit de
  backend. Nu geeft de UI door dat de klik al is gespeeld.

### MIDI-apparaat soms "in gebruik"
- Bij verbinden met een MIDI-ingang kreeg je soms de melding
  "MMSYSERR_ALLOCATED" of "could not create Windows MM MIDI input port".
  De app ruimt nu eerst eventuele oude verbindingen op, doet één
  herpoging na een paar milliseconden en toont, als het dan nog niet
  lukt, een nette melding: "'<device>' is in gebruik door een ander
  programma. Sluit dat programma en probeer opnieuw, of herstart
  Windows."

### Bijgeluiden standaard aan
- Motor en omgevingsruis stonden standaard uit bij een nieuw orgel; nu
  staan ze meteen aan zodra de set een opname heeft. Het totaalvolume
  begint op 100 % en wordt getoond als percentage. De bijgeluiden volgen
  standaard de uitgangskanalen van het eerste klavier (hoofdwerk), zodat
  motor en ruis op dezelfde speakers klinken als het orgel.

### Mini-mixer voor opnameposities
- Nieuw knopje bij de perspectief-knoppen in de werkbalk. Klik en je
  krijgt een kleine mixer met een schuif per positie. De bestaande
  luisterpositie-schuif blijft; alle posities worden nu standaard
  geladen zodat de schuif direct kan mengen.

### MIDI-kanaal leren vanuit het orgelscherm
- Rechtsklik op een klaviernaam — of raak die 2 seconden aan op een
  aanraakscherm — vraagt om de laagste en de hoogste toets, net als in
  Routing. Geen extra knop in beeld.

### Kleine verbetering
- Knop onderaan de bibliotheek heet nu "Open orgel…" (in elke taal), zodat
  duidelijk is dat je er zowel GrandOrgue- als Hauptwerk-definities mee
  opent.

## [0.8.97] - 2026-10-19

### QR-code voor tablet of telefoon
- Pc's met meerdere netwerkadressen (VPN, VirtualBox, Hyper-V naast de wifi)
  lieten slechts één QR-code zien, van het eerste adres. Als dat een
  virtueel adres was, kon de tablet er niet bij en kwam de melding
  `ERR_ADDRESS_UNREACHABLE`. De app toont nu een QR per gevonden adres,
  met een hint erbij als er meerdere zijn.
- Onder de QR's staat een korte uitleg: zorg dat tablet en pc op hetzelfde
  wifi-netwerk zitten (geen gast-netwerk) en dat Windows het netwerk als
  "Privé" markeert.

## [0.8.96] - 2026-10-17

### Bijwerkmelding pas als de release klaar is
- Direct na het publiceren van een nieuwe versie bestaat de release al,
  maar worden de installers nog gebouwd. De app meldde de nieuwe versie
  dan al, met een bijwerk- of downloadknop die nog niets kon. De melding
  verschijnt nu pas als alle installers klaar staan.

### Handleiding vanuit de bibliotheek
- Onderaan de bibliotheek, naast de samplesetmakers, staat een knop
  Handleiding: die opent de PDF in de taal van het programma.

### Kleine verbeteringen
- Bij het intoneren per pijp stond de virtuele divisie met
  effectregisters in de lijst, met een interne naam. Effectregisters
  hebben geen pijpen en staan daar niet meer.

## [0.8.95] - 2026-10-17

### MP3-opname met bijgeluiden
- De MP3-opname bevat nu ook de motor, het omgevingsgeluid, de
  effectregisters en de toets- en registerklikken, met hun eigen
  volumes. Tot nu toe nam de recorder alleen de pijpen op.
- Een orgel zonder opgeslagen instellingen begint met de eigen volumes
  voor motor, toetsen en registers op 0 dB, in plaats van de stand van
  het vorige orgel over te nemen.

## [0.8.94] - 2026-10-17

### Zwelkast per stem blijft gekoppeld
- Een pedaal die je aan een zwelkast uit de akoestische configuratie hebt
  gekoppeld (zwelkast per stem, via de wizard of Routing), viel bij het
  herladen van het orgel of het herstarten van de app weg: de pedaal
  veranderde het volume dan niet meer. De koppeling wordt nu bij elk laden
  teruggezet; gemeten ruim 20 dB demping bij een gesloten kast, ook na een
  herstart, terwijl registers buiten de kast gelijk blijven.

### Pijpintonatie: schuiven werken weer
- De schuiven voor volume en toonhoogte per pijp sprongen bij slepen met
  de muis meteen terug naar de oude waarde. Ze volgen nu de muis, de
  waarde blijft bewaard en de pijp en het register krijgen direct hun
  markering.

### Eigen volume voor motor, toetsen en registers
- In Orgel-instellingen → Klank → Bijgeluiden staan onder het totaal drie
  extra schuiven: Motor, Toetsen (toetsmechaniek) en Registers
  (registerklikken). Zo zet je een luide motoropname zachter zonder de
  toets- en registergeluiden mee te verlagen, of andersom. Per orgel
  bewaard; dubbelklik zet een schuif terug op 0 dB.
- De regel voor registerklikken bij de uitgangen van de bijgeluiden
  verscheen nooit, omdat het aantal registerklikken niet werd
  doorgegeven; dat is hersteld.

### Kleine verbeteringen
- Het menu Indeling klapt naar rechts uit als de knop dicht bij de
  linkerrand staat, zodat het op een smal tweede scherm niet meer wordt
  afgeknipt.
- Enter op een knop van een bibliotheekkaart (online zoeken, foto,
  verwijderen) laadde ook het orgel; nu alleen Enter op de kaart zelf.
- Het venster voor online zoeken naar een orgelfoto gebruikt de kleuren
  van het thema: geen donkere tekst meer op een donkere achtergrond.
- Test-API: `/status` geeft ook de piek van de bijgeluiden
  (`background_peak`), en `/swell/binding` kent de zwelkasten uit de
  akoestische configuratie.

## [0.8.93] - 2026-10-16

(0.8.92 waren lokale testbouwen; dit is de eerste uitgebrachte versie met onderstaande wijzigingen.)

### Instelbare startbuffer en snellere achtergrondlader
- De startbuffer per opname (het stuk van elke pijpopname dat vooraf in
  het geheugen staat) lag vast op 2 s en is nu instelbaar in Algemene
  instellingen → Audio uitvoer: 200 ms, 300 ms, 500 ms, 1 s of 2 s
  (standaard blijft 2 s). Bij een grote surround-set zakt het geheugen
  na laden met 200 ms van ruim 16 GB naar ruim 1,5 GB; de
  geheugenrem voor meerdere luisterposities rekent met de gekozen
  buffer en laat zo meer posities toe.
- De achtergrondlader werkt nu met 3 tot 8 werkers (één minder dan het
  aantal fysieke kernen, voorheen vast 3) en een eigen wachtrij in de
  audio-thread: verzoeken gaan in deadline-volgorde door (de stem waarvan
  de startbuffer het eerst opraakt gaat voor) en verzoeken van stemmen
  die inmiddels weg zijn vervallen. Een verzoek dat bij een tutti niet in
  de wachtrij paste wordt in een volgende callback alsnog ingestuurd; tot
  nu toe bleef zo'n stem voorgoed op zijn startbuffer hangen.
- Laadtellers (startbuffer-tekorten, wachtrij vol, laadlatentie) staan in
  het log (hooguit 1× per 5 s) en in de test-API (`/status` → `loader`,
  `POST /preload_ms`).

### Instelwizard: apparaat per profiel en werkende kanaalkeuze
- In de stappen Speakers en Hoofdtelefoon kies je nu zelf de driver en
  het apparaat voor dat profiel en sla je het op; voorheen kon de wizard
  alleen "de huidige uitgang" opslaan, zodat beide profielen hetzelfde
  apparaat kregen.
- De kanaalchips per klavier en de MIDI-kanaaltekst in de wizard
  verversten niet na een klik of na het inleren (functie-aanroep in de
  opmaak); ze volgen nu de werkelijke stand.

### Uitgangen van bijgeluiden en effectregisters
- De kanaalchips onder "Audio-uitgang bijgeluiden" (motor, omgevingsruis,
  effectregisters, tremulantruis) verversten niet na een klik; ze volgen nu
  de werkelijke stand. De rij Omgevingsruis heet nu "Omgevingsruis en
  mechaniekklikken" en verschijnt ook bij sets met register- of
  toetsmechaniek, omdat die klikken dezelfde uitgangen gebruiken.
- Effectregisters stonden daarnaast ook als "klavier" bij Routing, met een
  tweede, loze kanaalkeuze; die rij is weg.
- De wizard (stappen Speakers en Hoofdtelefoon) toont dezelfde chips voor
  bijgeluiden en effectregisters onder de klavieren.

### Orgelfoto zelf zoeken
- In het venster "Online zoeken" staat nu een zoekveld: typ kerk, plaats
  of orgelnaam en zoek daarmee direct, voor sets met te weinig gegevens.

### Akoestische configuratie (JM-ACOUSTICS.json)
- Een `.organ` kan via de sectie `[JMOrgueAcoustics]` naar een
  `JM-ACOUSTICS.json` naast de definitie verwijzen (neutraal contract
  `jm-orgue.acoustics`, schema 1; een oudere exporter-identificatie wordt
  als hetzelfde model gelezen). Het
  bestand wordt gelezen en gevalideerd (schema, unieke ID's, verwijzingen,
  relatieve paden binnen de orgelmap, bestandsgrootte, pijpbindingen tegen
  de geladen definitie); bij een fout speelt het orgel gewoon met de
  definitie en meldt Orgel-instellingen → Klank waarom.
- Zwelkasten per rank: ranks die de configuratie in een kast plaatst
  krijgen een eigen mengbus met eigen zweltrede (MIDI inleren bij de
  klavierinstellingen), los van het klavier waarop ze gespeeld worden;
  een gedeelde rank volgt zo bij koppels en overnames dezelfde kast.
  Routing en wind volgen de divisie van die rank.
- Impulsresponsen uit de set staan onder Klank en zijn met één knop als
  galm te gebruiken; de kanaalrollen zijn niet bevestigd, dus de eerste
  twee kanalen gelden als stereopaar. Een meerkanaals-IR werd voorheen
  als één lange monostroom gelezen (vier keer te lange, valse galm).
- Mengroutes, uitgangsbussen en effectovergangen worden nog niet
  automatisch geactiveerd (plan-fasen D en E).

## [0.8.91] - 2026-10-14

### Zwevende stemmen blijven zweven bij automatisch bijstemmen
- Het automatisch bijstemmen (0.8.85) trok ook een Voix céleste, Unda
  maris of een "zwevende" Viola di Gamba op de gelijkzwevende toon — de
  bewuste afwijking van een paar cent was weg en de zweving verdween.
  Hauptwerk markeert zulke rangen met "behoud afwijking", maar compacte
  definities en GrandOrgue-sets zonder PitchCorrection doen dat niet.
  Registers en rangen met een zwevings-naam (celeste/coelestis, unda
  maris, Schwebung, zwevend of "zw", vox angelica, voce umana, piffaro/
  fiffaro) houden nu hun eigen stemming (behoud 100 %); het log noemt
  welke. Een expliciete waarde uit de definitie blijft voorgaan.

### Wizard ook na "uit bibliotheek verwijderen"
- Een orgel dat uit de bibliotheek was verwijderd en opnieuw werd geladen
  kreeg de wizard niet: het zijbestand `.jm-settings.json` naast de set
  werd stil geïmporteerd en telde als "bestaande instellingen". Een
  import zonder wizard-vlag geldt nu als nieuw orgel; de wizard start
  met de geïmporteerde waarden al ingevuld.

## [0.8.90] - 2026-10-14

### Werkbalk: indelingsopties achter één knop "Indeling"
- Passend, knopmaten (breedte/hoogte), werken naast of onder elkaar,
  knopvorm en de plaats van de koppels staan nu in een uitklapmenu.
  Luisterpositie, perspectief en motor-sleutel blijven direct bereikbaar;
  er is meer ruimte voor de registers. Klik buiten het menu of Escape
  sluit het.

### Instellingen: onderwerpnavigatie bovenaan
- Beide instellingenschermen hebben een plakkende balk met onderwerpen
  (orgel: Klank, Wind, Perspectief, Bijgeluiden, Crescendo, Weergave,
  MIDI, Koppelingen; algemeen: Audio, Sampleset, Loops, MIDI,
  Terugkoppeling, Pistons, Online, Over). Een klik springt naar de
  sectiekop, zodat je minder hoeft te scrollen.

### Motor-sleutel is dé aan/uit; Stop-knop vervallen
- De Start/Stop-knop in de hoofdbalk is weg: de motor-sleutel op het
  orgelscherm is nu de enige aan/uit, ook voor sets zonder motor-opname
  (dan is hij "virtueel": geen windgeruis, wel geen klank zonder motor).
  Elke set start met de motor uit; een herlaad van hetzelfde orgel
  behoudt de stand. "Start" verschijnt alleen nog als de audio niet
  loopt (na een apparaatfout).
- In volledig scherm staat de sleutel in de bovenstrook — alleen zolang
  de werkbalk verborgen is, dus nooit twee sleutels op één scherm; extra
  registerschermen hebben er geen.

### Instelwizard bij een nieuw orgel
- Laad je een orgel dat nog geen opgeslagen instellingen heeft, dan
  start een wizard: MIDI-kanaal per klavier (speel een toets),
  zwelkasten en generaal crescendo (trede inleren), uitgangskanalen per
  klavier voor het speakerprofiel en voor het hoofdtelefoonprofiel. Elke
  stap is over te slaan of later te doen; "Wizard" in Orgel-instellingen
  → Routing start hem opnieuw. Orgels met bestaande instellingen krijgen
  hem niet.

### Instellingen als tabbladen
- De onderwerpbalk is een tabbladenrij geworden: per tab zie je alleen
  dat onderwerp, over de volle breedte; "Alles" geeft de oude complete
  lijst. Orgel: Klank (incl. wind, perspectief, bijgeluiden), Crescendo,
  Registersortering, Routing (MIDI, uitgangen, koppels, koppelingen,
  MIDI-speler). Algemeen: Audio uitvoer, Sample fix (aanloop + loops),
  MIDI (invoer + terugkoppeling), Knoppen inleren, Weergave, Update en
  feedback. Keuze wordt per scherm onthouden.

### Online fotozoeker: standaard beschikbaar, downloadfout verholpen
- De opt-in-schakelaar is vervallen: de wereldbol-knop staat altijd op de
  bibliotheekkaart. Er gaan nog steeds alleen zoektermen naar buiten.
- Een gekozen foto kwam niet binnen ("Onbekend afbeeldingsformaat:
  org&utm_campaign=…"): Commons plakt een querystring achter de
  bestands-URL en de extensie werd daarachter gelezen. De extensie komt
  nu uit het kale pad, met de Commons-titel als terugval.

### Melding "Motor uit — zet aan om te spelen"
- Loopt de audio maar staat de motor uit, dan toont het orgelscherm een
  duidelijke melding met een knop om de motor aan te zetten. Zo is
  direct duidelijk waarom het orgel geen geluid geeft.

## [0.8.89] - 2026-10-13

### Motor blijft aan bij een herlaad van hetzelfde orgel
- Een wissel van audio-apparaat (of het noodherstel van de audio) laadt
  het orgel opnieuw op de verse audio-thread; sinds 0.8.86 zette dat
  ook de motor uit, zodat het orgel na zo'n wissel stil bleef tot de
  sleutel weer werd omgezet. De motor start nu alleen uit bij een
  nieuw orgel; bij een herlaad van hetzelfde orgel blijft de stand
  staan. De bijgeluid-voices zelf werden bij zo'n herlaad al opnieuw
  geladen (volledige orgel-herlaad), dus daar was niets mis.

## [0.8.88] - 2026-10-13

### Online zoeken doorzoekt de hele set voor kerk, plaats en bouwer
- De fotozoeker (0.8.74) kende alleen naam, bouwer en plaats uit de
  bibliotheek-entry. Bij een gescande map is dat "Custom Samples" met
  het pad als plaats, en bij Hauptwerk- en GrandOrgue-sets staat de
  kerknaam vaak alleen in de opmerkingen van de orgeldefinitie of in
  het meegeleverde info-HTML. De zoeker leest nu lokaal alles mee: de
  ODF-kop (kerk, plaats, bouwer, opmerkingen), het Hauptwerk info-HTML
  uit het pakket, readme-/info-bestanden naast de set en het JM-Rec-
  manifest. Een kerknaam wordt herkend aan kerkwoorden in ruim twintig
  spellingen (kerk, church, Kirche, dom, cathedral, basilica, chapel,
  St./Sint/Saint, …); de plaats is het eerste adresdeel zonder postcode.
- Daaruit volgen tot vier zoekopdrachten — kerk + plaats, naam + plaats,
  bouwer + plaats en de oude combinatie — waarvan de treffers worden
  samengevoegd tot hoogstens zes. Naar buiten gaan alleen die
  zoektermen; paden en bestandsinhoud blijven lokaal. Vijf tests.

## [0.8.87] - 2026-10-13

### Tremulantstemmen worden nu ook bijgestemd
- Met de tremulant aan klonken registers op sommige sets vals, terwijl
  dezelfde registers zonder tremulant zuiver waren. Oorzaak: de
  tremulant-opname (bij Hauptwerk een aparte "tremmed"-rang met een
  eigen stemming) erfde de hertemper-correctie van de dróge pijp — de
  intonatiesleutel stript de tremulant-vlag. De tremulant-laag krijgt nu
  een eigen hertemper-invoer, gemeten op haar eigen WAV-smpl-chunk, en
  de audio-engine zoekt eerst die correctie op en pas daarna die van de
  droge pijp. Op een demoset met drie opnameposities en tremulant-
  rangen steeg het aantal bijgestemde pijpen daardoor van 2919 naar
  alle 4335 geladen pijpen.

## [0.8.86] - 2026-10-13

### Motor en tremulantruis: geen "aan/uit/aan/uit" meer
- Een motor- of tremulantruis-opname bestaat meestal uit een aanloop
  (de motor die opstart), een steady-state-loop en een staart; de
  loop-grenzen staan in de smpl-chunk van de WAV. JM-Orgue loopte het
  héle bestand, zodat de aanloop en de staart elke cyclus opnieuw te
  horen waren — het "aan/uit/aan/uit" uit de testronde. Bijgeluiden
  volgen nu de loop-punten: eenmaal de aanloop, daarna rond tussen
  loop-start en loop-einde, met een naadloos tweede steunpunt op de
  wrap. Zonder (geldige) loop-punten blijft het hele bestand loopen.
- Twee tests: loop-punten worden gevolgd; ongeldige loop-punten vallen
  terug op het hele bestand.

### Motor start uit
- Bij het laden van een set met motor-opname staat de motor nu uit,
  zoals op een echt orgel: de organist zet eerst de wind aan. Een
  eerder opgeslagen stand wordt niet meer teruggezet (zelfde regel als
  de effectregisters sinds 0.8.80). Sets zonder motor-opname klinken
  gewoon — daar bestaat de sleutel niet.

### Engine-standen overleven een apparaatwissel
- Na een wissel van audio-apparaat startte de nieuwe audio-thread op
  zijn defaults: motor weer aan, bijgeluid-routing weer front,
  toonhoogte-correctie nul, automatisch bijstemmen op engine-default.
  De state-spiegel gaat nu bij elke herstart mee.

## [0.8.85] - 2026-10-13

### Pijpen automatisch bijstemmen (gelijkzwevend) — standaard aan
- Dit is wat Piotr eigenlijk vroeg bij Landau: elke pijp op zijn
  gelijkzwevende target brengen, niet een globale schuif. De 0.8.84-
  slider blijft als fine-tune, maar is niet meer het hoofdantwoord.
- De retune-pijplijn bestond al (sinds 0.7.38) en vult `measured_cents`
  nu óók vanuit de WAV-smpl-chunk als de ODF geen expliciete pitch-
  info bevat (Pitch_SpecificationMethodCode / Pitch_OriginalOrgan_PitchHz).
  Alleen was de retune-vlag in de audio-engine standaard uit, waardoor
  elke sampleset die geen "Origineel-stemming"-metadata heeft naar
  bestandstoon ging — hoorbaar vals bij Landau en vele vrije demo-sets.
- Nieuwe `AudioCommand::SetAutoRetune(bool)` zet `retune_on` los van
  `SetTemperament`; standaard aan. In de callback nu
  `retune_on_eff = retune_from_temp || auto_retune_on`.
- Nieuwe toggle "Pijpen automatisch bijstemmen" in Algemene instellingen
  → MIDI, bij Doorlopend klavier en Toonhoogte-correctie. Standaard aan.
  Uitzetten geeft weer "Origineel-stemming" (bestandstoon). Per orgel
  opgeslagen in `.jm-settings.json` via `auto_retune`.
- Werking samen met doorlopend klavier: de bron-pijp wordt via retune
  op haar target gezet; vervolgens brengt de halftonen-shift van
  `pijp_voor_noot` de pijp naar de gevraagde noot. Zo is de vervanging
  klopend ook bij afwijkende bron-samples.

## [0.8.84] - 2026-10-13

### Toonhoogte-correctie per orgel voor "valse" sets
- Een samplesetter die zijn opnamen op bv. 466 Hz of 415 Hz heeft gemaakt
  maar de base-pitch niet in de orgeldefinitie heeft gezet, laat JM-Orgue
  de samples op bestandstoon spelen: hoorbaar vals. Doorlopend-klavier
  speelt de dichtstbijzijnde pijp af met een halftonen-shift; dat helpt
  bij een afwezige pijp, maar niet bij een pijp die zelf fout gestemd
  is.
- Nieuwe schuif in Algemene instellingen → MIDI → "Toonhoogte-correctie"
  (−100…+100 cent) verschuift alle pijpen samen. Werkt onafhankelijk
  van temperament en voicing. Nul = geen correctie. Wordt per orgel
  opgeslagen. Een halve toon = 100 cent.
- Interne weg: `AudioCommand::SetPitchOffsetCents` zet `pitch_offset_mul`
  = 2^(cents/1200) als extra factor op `voice.rate` in `MengBlok` zodat
  elke klinkende én nieuwe noot direct meeschuift.

## [0.8.83] - 2026-10-13

### Perspectief op het hoofdscherm
- Bij samplesets met meerdere opnameperspectieven (close/front/rear/dry)
  moest de organist naar Algemene instellingen → Perspectieven om een
  perspectief te schakelen. Dat is nu een rijtje compacte knoppen in de
  werkbalk van het hoofdscherm; één klik schakelt een perspectief aan
  of uit, met directe mix (geen herlaad). De keuze blijft bewaard, net
  als voor 0.8.83.

## [0.8.82] - 2026-10-13

### Audio-uitgangen per bijgeluid en effectregister
- Bijgeluiden (motor, omgevingsruis), effectregisters (Cymbelstern,
  Vogelsang, Cuculus …) en tremulantruis gingen altijd naar kanalen 1-2
  (front L/R), hard. Op surround-opstellingen met de werken op 3-4 of
  5-6 hoorde de organist deze geluiden niet. Vanaf nu is per soort een
  eigen uitgangs-selectie beschikbaar: Algemene instellingen → MIDI →
  "Audio-uitgang bijgeluiden" (één rij per aanwezige soort). Standaard
  blijft [1,2]; de keuze wordt per orgel opgeslagen. Registerklikken van
  effectregisters delen de routing van de effectregister-soort, zodat
  ze op dezelfde speaker klinken als de knop zelf.

## [0.8.81] - 2026-10-13

### Motor-sleutel: alleen hoofdscherm en echt uit
- Op installaties met extra registerschermen stond de motor-sleutel op
  elk scherm, waarbij elk scherm zijn eigen tekstje "aan/uit" liet zien
  en bij een wissel niet synchroon liep. De sleutel staat nu uitsluitend
  op het hoofdscherm, zodat er geen misverstand meer is over welke
  stand geldt.
- Belangrijker: met de motor uit klonk de orgel-wind-opname wel dempend
  weg, maar als de organist een toets aansloeg speelden de pijpen
  gewoon door. Dat was niet realistisch (en dat was ook de vraag van
  Piotr). De audio-engine negeert nu elke nieuwe NoteOn zolang de motor
  uit staat. Al klinkende noten doven af via hun eigen release — net
  zoals bij een echt orgel waarvan de wind wegvalt.

### "__toys__" niet meer zichtbaar in orgel-instellingen
- Op het tabblad "Orgel-instellingen → MIDI" verscheen de virtuele
  effectregister-divisie als "__toys__". Nu toont dat tabblad net als
  de rest van de schermen de vertaalde naam ("Effectregisters").

### Afbeelding verversen door de kaart ingedrukt te houden
- Vond de automatische zoeker in de bibliotheek een nét niet-passende
  foto, dan was er geen manier om haar opnieuw te laten zoeken zonder
  eerst een handmatige keuze te maken en die weer terug te zetten.
  Houd nu een bibliotheekkaart drie seconden ingedrukt om de foto
  opnieuw te laten zoeken; de cache van die ene entry wordt gewist en
  de zoeker start vers (inclusief Wikimedia-Commons-zoekopdracht als
  die staat ingeschakeld). Een korte klik laadt het orgel zoals
  voorheen.

## [0.8.80] - 2026-10-13

### Effectregisters starten altijd uit
- Een eerder opgeslagen aan-stand werd bij een orgellaad teruggezet,
  waardoor Cymbelstern of Cuculus bij het openen van het orgel direct
  afspeelde. Nu starten alle effectregisters uit, ongeacht wat in de
  instellingen staat; de stand wordt ook niet meer opgeslagen. Zet ze
  tijdens het spelen aan met de knoppen in de divisie
  "Effectregisters".

## [0.8.79] - 2026-10-13

### Effectregisters: aan/uit nu wél zichtbaar
- De aan/uit-stand van de effectregisters bleef hangen op "uit", zelfs
  nadat de knop geklikt was. Oorzaak: de `buildDisplayOrgan`-helper
  gebruikte `toysAan` als closure-variabele, maar had hem niet als
  afhankelijkheid, dus Svelte wist niet dat de displayOrgan opnieuw
  gebouwd moest worden na een klik. `toysAan` is nu een parameter en de
  reactive statement geeft hem mee — de knop wordt direct bijgewerkt.
- De pseudo-interne stop-ID voor effectregisters staat op 0 (geen echte
  registerklik-sample), zodat `play_stop_click_now` wordt overgeslagen
  en er geen phantom-klik meer wordt gevuurd.

## [0.8.78] - 2026-10-13

### Registerklik nu op pointerdown, niet op click
- Het klikgeluid werd via `on:click` verstuurd, en dat vuurt pas als de
  muisknop weer wordt losgelaten (100-200 ms na indrukken, en met een
  korte wachttijd op dubbele klik). Nu wordt `play_stop_click_now` al bij
  `pointerdown` verstuurd — hoorbaar op het moment van indrukken. De
  echte toggle gebeurt nog steeds op `click`, zodat slepen of annuleren
  blijft werken; de klik zelf heeft geen effect op de registratie.

## [0.8.77] - 2026-10-13

### Divisienaam gebruikt nu `display_name`
- De werkknop bovenaan en de divisie-header op het orgelscherm toonden
  de interne naam. Voor de virtuele speelgoeddivisie (0.8.75) stond daar
  "__toys__" in plaats van de vertaalde "Effectregisters". Beide plekken
  tonen nu `display_name` als die er is, met de interne naam als
  terugval.

## [0.8.76] - 2026-10-13

### Registerklik hoorbaar op het moment van de muisklik
- Het klikgeluid van een registerwissel kwam enkele milliseconden na de
  klik, omdat het pas na de DTO-update + voice-synchronisatie van
  `toggle_stop` werd verstuurd. Nu gaat het klikcommando parallel aan
  `toggle_stop` naar de audio-engine (nieuwe lichte `play_stop_click_now`),
  zodat de klik samenvalt met de muisklik.

### "Effectregisters" per taal
- De virtuele speelgoeddivisie (0.8.75) heet nu "Effectregisters" (en per
  taal: Effect registers, Effektregister, Registres d’effets, Registros
  de efectos, Registri degli effetti, Rejestry efektów).

## [0.8.75] - 2026-10-13

### Speelgoedregisters nu als eigen divisie
- Speelgoed (cimbelster, nachtegaal, koekoek …) staat niet meer als
  losse knoppen in de werkbalk of in het bovenste werk, maar als een
  eigen virtuele divisie "Speelgoed" in de werken-rij. Daarmee is hij
  net als elke andere divisie tonen of verbergen. De oude werkbalk-knop
  (ster) is vervallen.

### Dubbele speelgoedknoppen weg
- Op sets met opnameperspectieven (close/front/rear) kwamen de speelgoed-
  switches via elk perspectief door, waardoor Cimbelstern, Vogelsang en
  Cuculus bijvoorbeeld op Nitra drie keer in de werkbalk stonden. De
  deduplicatie in de Hauptwerk-importer groepeert nu op (soort, naam) in
  plaats van (soort, schakelaar-ID), zodat elke speelgoedknop maar één
  keer verschijnt — ongeacht hoeveel perspectieven de set heeft.

## [0.8.74] - 2026-10-13

### Online zoeken naar orgelfoto’s (opt-in)
- Nieuwe knop op elke bibliotheekkaart (wereldbol) om bij Wikimedia
  Commons te zoeken naar een foto van het orgel. Toont top-3 miniaturen;
  klik om er een te gebruiken. De bronverwijzing, maker en licentie
  worden onder de kaart getoond én in de bibliotheek bewaard.
- **Standaard uit.** Zet aan in Algemene Instellingen → "Online zoeken
  naar orgelfoto’s". Pas dan verschijnt de knop op de kaarten en gaan er
  verzoeken naar externe servers.
- Alleen de orgelnaam, de bouwer en de plaatsnaam uit de bibliotheek
  worden als zoekterm meegestuurd — nooit het pad naar de set.
- Enkel vrij te gebruiken beelden (Wikimedia Commons, CC/PD), met een
  minimumafmeting en formaatlimiet, lokaal bewaard in de app-datamap.
- Nieuwe module `library_online.rs` met tests voor zoekterm, URL-encoding
  en opschoning van maker/caption-tekst.

## [0.8.73] - 2026-10-13

### Pedaal-Cornet terug naar tongwerk, manuaal-Cornet 8' blijft mixtuur
- 0.8.72 draaide de Cornet-regel om; 0.8.73 zet hem terug. Een pedaal-
  Cornet is vaak een tongwerk (Spaans/Portugees orgel, de "Corneta" bass),
  een manuaal-Cornet 8' is een cornet-mixtuur (vulstem), en een
  manuaal-Cornet 4'/2' blijft tongwerk (Spaanse "Corneta").

### Bibliotheek vindt de orgelfoto beter
- De diepe scan koos regelmatig een paneelachtergrond uit mappen als
  `CrescendoProg`, `SimpleJamb`, `Panel…` enz. — groot genoeg, maar geen
  orgelfoto. Nu krijgen die UI-mappen een strafpunt, en de officiële
  Hauptwerk-infomap `Images\OrganInfo` wint vóór elke andere scan.
- Namenlijst herzien: specifieke namen zoals `PH.jpg` (Hauptwerk-
  pakketfoto), `Front`, `OrganInfo`, `Photo` en `Foto` krijgen voorrang,
  en de generieke naamhint `background` (die bij elke knop in de set
  terugkeerde) is uit de scoring. De zoektocht wordt opnieuw gedraaid
  voor alle entries bij deze versie.

## [0.8.72] - 2026-10-13

### Pedaal-Cornet is géén tongwerk
- Een pedaal-Cornet (5 1/3', 4') werd als tongwerk gekleurd. Dat is onjuist:
  een pedaal-Cornet is een labiale vulstem (een cornet-mixtuur), ongeacht
  de voetmaat. Alleen een manuaal-Cornet van 4' of 2' blijft tongwerk —
  dat is de Spaanse "Corneta". De bijpassende tests zijn bijgewerkt.

### Typo "Tompeta" wordt alsnog als tongwerk herkend
- Sommige sampleset-makers schrijven de Chamade-register-naam zonder r:
  "Tompeta brillante" in plaats van "Trompeta brillante". De tongwerk-
  detectie zocht alleen op "trompet" en viel voor zo'n typo op Principaal
  terug. Nu telt ook "tompet(a)".

## [0.8.71] - 2026-10-13

### Compacte Hauptwerk-definities: schakelaarnamen eindelijk herkend
- De compacte lezer leest nu de naam, de "standaard aan"-vlag en de
  "klikbaar"-vlag van iedere schakelaar; ook `ControllingPalletSwitchID`
  op de pijpen. Daarmee werken bijgeluiden (motor, ruimtegeluid,
  tremulantruis, speelgoed) óók op compacte Hauptwerk-sets, net als op de
  gewone. De twee Y/N-vlaggen worden robuust gekozen op basis van hun
  "Y"-telling (`DefaultToEngaged` = de letter met weinig Y's,
  `Clickable` = die met veel), ongeacht de schemapositie.
- Nieuwe test: `switch_jn_vlaggen_komen_uit_de_telling` controleert de
  keuze en de Hauptwerk-standaardwaarde (N) voor weggelaten velden.

### Speelgoedregisters alleen tonen als de naam dat zegt
- Op compacte sets gingen combinatie-vastleg-knoppen, memory-advance en
  pistons ook door als speelgoed (klikbaar, standaard uit) — soms
  tientallen tegelijk. De Hauptwerk-importer eist nu dat de switch-naam
  (of de bedienende knop) een echte speelgoedmarker bevat, dezelfde lijst
  die GrandOrgue al gebruikt (cymbelstern, nachtegaal, koekoek, carillon
  …). Zonder match verschijnt er geen knop.

### Mengwerk zonder bekende sterkte: geen voetmaat
- Een mengwerk waarvan het aantal pijpenrijen niet uit de naam, het set-
  bestand of een JM-Rec-manifest kan worden afgeleid, kreeg tot nu toe
  toch een voetmaat uit de laagste rang (bv. "4'" bij een Mixtuur). Dat
  nummer is óf toeval óf misleidend. Nu laat de UI de voetmaat leeg zodat
  de organist weet dat de sterkte onbekend is. Een niet-mengwerk houdt
  natuurlijk zijn voetmaat.

## [0.8.5] - 2026-10-13

### Tremulantruis per divisie
- Het mechanische geluid van de tremulant (0.8.4) liep mee zodra ergens
  een tremulant aan stond, ook die van een ander werk. Nu hoort elke ruis
  bij de divisie waarvan de tremulant hem bedient en volgt hij alleen die
  tremulant — ook de nagebootste tremulant (synth-LFO) van dat werk.
- De divisie volgt uit de orgeldefinitie, in deze volgorde: de schakelaar
  die de ruisschakelaar aanstuurt (de tremulant zelf), het nummer in de
  naam ("Tremulant 1 Noise" → tremulant 1), de divisienaam in de naam
  ("Trémolo Récit expressif" → Récit expressif, "Tremulant II" → Manual
  II) en, als maar één werk tremulant-opnamen heeft, dat werk. Zonder
  match blijft het oude gedrag (volgt elke tremulant). Bij een
  GrandOrgue-uitgave is het manual waarin de ruisstop staat de divisie.
- Nieuwe test: `tremulant_divisie_uit_naam` (naam-matching met en zonder
  accenten, Romeinse cijfers, nummer in de schakelaarnaam).

## [0.8.4] - 2026-10-13

### Doorlopend klavier op de juiste toonhoogte
- Een toets buiten het opgenomen bereik van een register speelt nu de
  dichtstbijzijnde pijp, verschoven naar de echte toonhoogte: de hoogste
  pijp een paar halve tonen omhoog, de laagste omlaag. Tot 0.8.3 vouwde
  het doorlopende klavier zo'n toets per octaaf terug, waardoor hij een
  octaaf te laag (of te hoog) klonk. De verschuiving reist mee door de
  hele notenroute (direct, koppels, registratieherstel, overloopbuffer)
  en wordt overgeërfd door de release-staart en de tremulantwissel, zodat
  dezelfde pijp voor twee toetsen tegelijk kan klinken zonder dat de ene
  NoteOff de andere afbreekt. Grens: twee octaven buiten het bereik.
  Geldt ook voor registers met een kortere omvang dan het klavier, zoals
  een zwevende stem die pas bij g begint.

### Vier nieuwe demosets onderzocht (één ervan in Hauptwerk- én GrandOrgue-uitgave)
- **Tremulant-opnamen in schakelnetwerk-sets.** Een set zonder StopRank-
  objecten (0.8.3) kan per positie een tweede rang "… (close, tremmed)"
  hebben, waarvan de pallets via de tremulantschakelaar lopen. De
  terugval vond daarvoor hetzelfde register en maakte er een tweede laag
  van: dubbel geluid zonder tremulant, en geen tremulant mét. De tremmed
  rang wordt nu de tremulantlaag van zijn droge tegenhanger, precies
  zoals een StopRank-object dat met AlternateRankID zou doen.
- **Vierde luisterpositie "middle".** Een set met close/front/middle/rear
  krijgt de middenpositie tussen front en rear op de luisterschuif; tot
  nu toe werd dat label niet herkend en viel die laag buiten de as.
- **Speelgoed achter een hulpschakelaar.** Een cimbelster waarvan de
  ruispijp aan een niet-klikbare hulpschakelaar hangt ("Zimbelstern
  Noise") die via één koppeling aan de echte knop zit, krijgt nu de knop
  op de werkbalk, met de naam van die knop.
- **Tremulantruis.** Het mechanische geluid van de tremulant zelf
  ("Tremulant Noise", "Tremolo … Noise") loopt mee zolang ergens een
  tremulant aan staat, in plaats van genegeerd te worden.
- **Toetsmechaniek-prefix via de definitie.** De koppeling van de
  toetsklik-ranks aan het klavier kent nu ook de afkortingen die de set
  zelf opgeeft (Keyboard.ShortName), de divisienaam zelf en een Romeins
  cijfer als laatste woord ("I" → "Manual I"). Daarmee landen de
  toetsklikken van alle vier de sets op het goede klavier.
- **GrandOrgue-uitgave: blower, ruimtegeluid, cimbelster en
  toetsmechaniek.** De GrandOrgue-versie van zo'n set noemt zijn
  doorlopende geluiden "Stop attack noise Blower" / "… Ambient noise" /
  "… Zimbelstern" en zet het toetsmechaniek als stops "Key action
  {klavier} Attack/Release" in het manual zelf. De blower en het
  ruimtegeluid werden daardoor overgeslagen (het voorzetsel werd als
  registerklik gelezen), de cimbelster kreeg geen knop en de toetsklikken
  bestonden voor GrandOrgue-sets nog helemaal niet. Alle vier werken nu;
  de knop op de werkbalk heet gewoon "Zimbelstern".

### Speelgoedregisters als registerknop, motor als sleutelschakelaar
- **Speelgoed in het werk.** Cimbelster, nachtegaal en soortgelijke
  effectregisters stonden alleen als knopje in de werkbalk. Een nieuwe
  werkbalkknop (ster) zet ze, net als de koppels, als registerknop in het
  bovenste werk op het scherm — dezelfde maat en hetzelfde porselein als
  een koppelknop, cursief zodat ze herkenbaar blijven. Per orgel
  onthouden; de werkbalk toont ze dan niet meer dubbel.
- **Motor als sleutelschakelaar.** De motorknop was een tandwieltje dat
  alleen van kleur veranderde. Nu is het een sleutelschakelaar zoals op
  een speeltafel: een rond metalen schild met een sleutelgleuf die van 0
  naar I draait, een lampje dat groen oplicht en de stand ("aan"/"uit")
  in tekst.

### Rooktest
- Vier demosets geladen en bespeeld via de test-API: een set met één
  positie (Hauptwerk- én GrandOrgue-uitgave, 22 registers, 146
  toetsklikken, blower/ruimtegeluid/tremulantruis/cimbelster), een
  schakelnetwerk-set met drie posities (16 registers, 21 tremmed rangen
  gekoppeld, 942 pijpen op originele toon, 204 toetsklikken op I/II/III/P,
  twee stemmen per noot mét en zónder tremulant) en een set met vier
  posities (11 registers, close/front/middle/rear, 246 toetsklikken, 1176
  pijpen op originele toon). Doorlopend klavier: een toets onder én boven
  het bereik van een zwevende stem klinkt als eigen stem naast de
  gewone, en loslaten raakt alleen de eigen stem. Geen drops.

### Tests
- Sampler 89 (vier nieuw), app 364 (één nieuw): dichtstbijzijnde pijp met
  verschuiving, tremmed rang in het schakelnetwerk, middle/tremmed-labels,
  prefix-terugval, GrandOrgue-toetsmechaniek en -bijgeluiden met
  voorzetsel.

## [0.8.3] - 2026-10-13

### Hauptwerk-sets met een schakelnetwerk laden nu
- Nieuwere Hauptwerk-sets van een bekende maker (hier getest met een
  demoset van vier werken) bevatten géén StopRank-objecten meer: de
  verbinding register → pijp loopt via een schakelnetwerk van ruim
  tienduizend schakelaars en koppelingen, waarin toets én register samen
  de pallet van elke pijp bedienen. JM-Orgue vond daardoor nul registers
  en weigerde de set. De importer loopt dat netwerk nu per pijp terug
  (hoogstens acht stappen), vindt register en toets, en bouwt daaruit
  dezelfde register/rank-koppelingen die de rest van de import verwacht.
  Een 4'-register op een 8'-rang krijgt daarbij vanzelf de juiste
  verschuiving. Resultaat op de demo: 17 registers, 4 divisies, 3
  opnameposities, 2502 pijpen, blower en ruimtegeluid, 50 registerklikken
  en 189 toetsklikken.
- **Toetsmechaniek zonder prefix in de registernamen.** De eerder geteste
  demoset noemt zijn registers "RP Copula maior 8'", waaruit de koppeling
  van de toetsklik-ranks ("RP Key action noises") aan het klavier werd
  afgeleid; de nieuwe set noemt ze "Bordun 16" zonder prefix. De koppeling valt nu terug op de
  divisienaam zelf: "HW" past in "Hauptwerk", "SW" in "Schwellwerk", "P"
  kiest het pedaal boven een Positiv.
- **Toetsmechaniek na een herstart.** De voorkeur werd pas ná het laden
  uit de instellingen hersteld, zodat het klikkende klavier na een
  herstart van het programma stil bleef tot een handmatig herladen. De
  laadroute leest de opgeslagen voorkeur nu direct.
- **"Rauschquinte" is een register.** De ruisfilter zocht op "rausch" en
  nam daardoor Rauschquinte, Rauschpfeife en Rauschwerk voor ruis aan: ze
  verdwenen van het scherm en liepen sinds 0.7.97 zelfs als ambient-loop
  mee. Nu geldt "rauschen" (en "Gebläse" voor de Duitse blower).
- **Ruimere grens voor vervangen pijpen.** De plausibiliteitsgrens van
  600 cent gold ook voor de expliciete Hauptwerk-correctie `origineel −
  bestandstoon`; de hoogste toets van een Tuba 8' in de geteste set leent een
  bestand zes halve tonen lager (+604 cent) en bleef daardoor op de
  verkeerde toon. Voor die expliciet opgegeven waarden geldt nu 1300 cent.
- Nieuwe tests: `stopranks_uit_schakelnetwerk` en
  `divisie_voor_prefix_valt_terug_op_divisienaam`; de ruisfiltertest kent
  nu Rauschquinte, Rauschpfeife, Windrauschen en Gebläse.

## [0.8.2] - 2026-10-12

### Geheugenrem rekent in buffers
- De rem op "alles laden" uit 0.8.1 schatte het geheugen per pijp, maar een
  pijp bestaat uit meerdere buffers: attack, tot drie releases en de
  tremulantlaag. Gemeten op een grote surround-set: 4146 pijpen in één
  positie = 20 168 buffers = 15,4 GB, ruim vier keer de oude schatting.
  De rem telt nu de buffers zoals de laadroute ze straks laadt, met 0,79 MB
  per buffer; op de testset met drie posities (± 9 GB geschat, 7,1 GB
  gemeten) blijven alle posities aan, op de surround-set zou "alles laden"
  op een pc met 32 GB tot één positie worden teruggebracht.
- Gecomprimeerde Hauptwerk-definities: de switches worden nu via dezelfde
  lezer opgehaald als de overige objecten. Omdat de compacte lezer van een
  switch alleen het nummer kent, worden motor en speelgoedregisters op
  zulke sets nog niet herkend; dat volgt wanneer er een set mét zulke
  opnamen beschikbaar is (de surround-set op de testpc heeft ze niet: haar
  map "blower" bevat alleen de afbeelding van de windindicator).

## [0.8.1] - 2026-10-12

### Nazorg na controle van 0.7.94 t/m 0.8.0
Een extra controleronde over het werk van vandaag, met een rooktest op een
grote Hauptwerk-set met drie opnameposities. Zeven punten gevonden en
verholpen:

- **Speelgoedregisters liepen uit de hand.** De herkenning pakte álle
  pijpen in de mechaniek-ranks mee, dus elke toets en elk register werd
  een "speelgoedregister": 180 knoppen in de werkbalk en 180 loop-stemmen
  in het geheugen. Nu tellen alleen de pijpen in de kale "Noises"-rank; de
  ranks "Stop action …" en "Key action …" zijn mechaniek en blijven buiten.
- **Blower werd gemist.** Zijn schakelaar staat standaard uit en wordt bij
  het laden via een koppeling aangezet; de naam is nu leidend. De motor
  klinkt weer.
- **Galm van sets met één opnamepositie stond op 20 %.** De galmkoppeling
  aan de luisterpositie (0.7.100) gold ook zonder schuif. Nu alleen bij
  twee of meer posities, en zachter: 50 % bij het orgel tot 100 % achter
  in de kerk.
- **Polyfonie maal het aantal posities.** Voor elke geladen positie werd
  een stem aangemaakt, ook voor stille. Nu krijgen alleen de hoorbare
  positie(s) en hun directe buren een stem: hoogstens vier, hoe veel
  posities een set ook heeft. Gemeten: 2 stemmen per noot op een set met
  drie posities, voorheen 3.
- **Dubbel geluid bij GrandOrgue-sets met een ongelabelde eerste laag.**
  Een "(rear)"-rank als extra laag werd standaard aangezet en klonk over
  de altijd-aan eerste laag heen. Zulke sets houden nu het oude gedrag
  (uit, in de instellingen aan te zetten).
- **Geen rem op het geheugen.** "Alles laden" kon op een krappe pc met
  een grote surround-set het geheugen vol laden. Past de schatting niet
  in de helft van het fysieke geheugen, dan blijft alleen de positie het
  dichtst bij het orgel aan (met logregel; zelf aan te passen).
- **Bijgeluiden konden de uitgang over ±1,0 duwen.** De mix kwam ná de
  begrenzer; nu wordt de som begrensd.

Verder: MIDI-leren negeert een wiebelende zweltrede (bindt pas bij 16
eenheden beweging of een knopwaarde), oude bijgeluiden en klikbuffers
worden buiten de audio-thread opgeruimd, het vinkje "Toetsmechaniek"
verschijnt alleen bij sets die toetsklikken hebben, en de logregel over
de originele pijptoon telt alleen pijpen met een echte correctie (bij de
testset 84 in plaats van alle 1614).

## [0.8.0] - 2026-10-12

### Grote stap: akoestische mechaniek en een nieuwe luisterpositie
Deze release bundelt een lange reeks werk sinds 0.7.93: een nieuwe
luisterpositie-schuif die naar de rest van het geluid luistert, alle
akoestische mechaniekgeluiden van een echt orgel (blaasbalg,
ruimtegeluid, speelgoedregisters, register-klikken, klikkend klavier) en
betere ondersteuning van sampleset-makers die vervangen of hergestemde
pijpen in hun orgeldefinitie zetten.

### Toonhoogte (eerder 0.7.94)
- Hauptwerk-import leest `Pitch_OriginalOrgan_PitchHz` nu voor élke pijp
  waar hij is gevuld, los van de methodecode. Vervangen pijpen (zoals in
  de demosets van een bekende maker) klinken daardoor op de juiste orgeltoon,
  ook in de stand "Origineel". De hertemper-formule gebruikt die
  originele toon om bij een gedeeltelijk behouden stemming naar de echte
  pijptoon te trekken.

### Luisterpositie (0.7.95 + 0.7.100)
- Nieuwe schuif **Luisterpositie** in de werkbalk: links staat u bij het
  orgel, rechts helemaal achter in de kerk. De opnameposities van de
  sampleset (dry → close → front → rear → diffuse) worden met een
  equal-power crossfade gemengd; op een merkstreep klinkt precies één
  positie, in het midden een gelijke mix.
- Alle opnameposities worden standaard geladen zodat er geen herladen
  meer nodig is om een andere positie te kiezen. In Orgel-instellingen
  blijven de aan/uit-vinkjes als noodrem voor een krappe pc.
- De nagalm volgt de luisterpositie: op "bij orgel" nog 20 % van wat u
  in de instellingen koos, achter in de kerk 100 %.

### Bijgeluiden (0.7.96 + 0.7.97 + 0.7.98)
- Doorlopende achtergrondgeluiden uit de sampleset — orgelmotor,
  blaasbalg en ruimtegeluid — zijn hoorbaar. GrandOrgue-stops met
  `AcceptsRetuning=N` en de Hauptwerk-switches NoiseSwitch en Blower
  worden allebei herkend.
- **Motor-knop** in de werkbalk met klikloze fade in en uit.
- **Volumeschuif** voor alle bijgeluiden samen, in Orgel-instellingen.
- **Speelgoedregisters** (Cymbelstern, Vogelsang, Cuculus en
  soortgelijke) verschijnen als klikbare knoppen in de werkbalk.

### Registermechaniek (0.7.99 + 0.7.101)
- Het klikken van registers bij aanzetten en uitzetten wordt afgespeeld,
  per registerwissel. Werkt voor Hauptwerk-sets (via
  `ControllingSwitchID` op pijpen in de ranks "Stop action noises
  Attack/Release") én voor GrandOrgue-sets (via de ruisstops
  "Stop attack noise {naam}" / "Stop release noise {naam}" per register).

### Toetsmechaniek (0.7.102 + 0.7.103 + 0.8.0)
- Hauptwerk-sampleset-makers nemen soms het aanslag- en loslaatgeluid
  van elke individuele toets op. JM-Orgue speelt dat nu per MIDI NoteOn
  en NoteOff af, per klavier.
- Standaard uit in Orgel-instellingen → Bijgeluiden → "Toetsmechaniek
  (klikkend klavier)" wegens het geheugen; aanzetten vraagt een herladen.
- Deze versie knipt de toetsklikken op maximaal 300 ms, zodat de
  RAM-impact bescheiden blijft (factor 3 à 10 lichter dan ongeknipt).

### MIDI-leren (0.7.104)
- De luisterpositie-schuif en de bijgeluiden-master krijgen een klein
  MIDI-leer-knopje ernaast. Druk op het pijltje, draai een regelaar op
  uw speeltafel en de koppeling staat. Per orgel bewaard.

### Onder de motorkap
- Nieuwe audio-sub-engine `background_sounds.rs` met klikloze fade,
  loop-wrap, lineaire interpolatie en één-shot-mixen voor klikken; mixt
  direct in de cpal-output buiten master-gain en galm.
- Hauptwerk-import ondersteunt pijpen op switches (buiten elke Stop om):
  motor en ambient komen daarvoor binnen, speelgoedregisters en
  mechaniek-ranks ook.
- Testsuite: 361 tests groen (24 nieuwe sinds 0.7.93).

### Nog niet in deze versie
- GrandOrgue-toetsmechaniek: nog geen voorbeeldset in de werkmap, dus
  nog geen import-regels. Komt wanneer een set erom vraagt.

## [0.7.104] - 2026-10-12

### MIDI-leren voor luisterpositie en bijgeluiden
- De luisterpositie-schuif (0.7.95) en de bijgeluiden-master (0.7.97)
  krijgen nu een klein MIDI-leer-knopje ernaast. Druk op het pijltje, draai
  aan een regelaar op uw speeltafel en de koppeling staat. De waarde van
  0–127 wordt lineair naar het bereik van de schuif omgerekend.
- Een geleerde koppeling wordt getoond als een stip; klik erop om opnieuw
  te leren. Bindingen worden per orgel bewaard, zoals de zweltreden.
- Nieuwe tauri-commands `misc_cc_learn`, `misc_cc_learn_cancel`,
  `misc_cc_clear`, `misc_cc_get_bindings` en
  `get_and_clear_misc_cc_pending`. De UI pollt de pending-map elke 150 ms
  en past de schuiven aan via dezelfde setters als bij een handmatige
  wijziging; zo loopt de luisterpositie-crossfade over het bestaande pad.

## [0.7.103] - 2026-10-12

### Toetsmechaniek: ook de loslaat-klik
- Een echte orgelklaviatuur klikt niet alleen bij het aanslaan, ook bij het
  loslaten. De toetsmechaniek uit 0.7.102 krijgt die loslaat-klik er nu bij
  (de ranks "{prefix} Key action noises Release" bij Hauptwerk-sets).
  Elke MIDI NoteOff speelt per klavier de loslaat-klik af, los van de
  registratie — het is een mechanisch geluid, geen pijpklank.
- Werkt alleen wanneer "Toetsmechaniek (klikkend klavier)" aan staat in
  Orgel-instellingen → Bijgeluiden.
- Op de geteste demoset: 56 loslaat-klikken per klavier × 3 klavieren
  samen met de aanslag-klikken van 0.7.102.

## [0.7.102] - 2026-10-12

### Toetsmechaniek: het klikken van de klavieren
- Hauptwerk-sampleset-makers nemen soms het aanslag-geluid van de klavieren
  op: het klikken van elke individuele toets wanneer je hem indrukt. JM-Orgue
  herkent dat nu bij het laden en kan het afspelen voor elke MIDI NoteOn,
  per klavier. Dat geeft het mechanische karakter van een echt orgel.
- **Standaard uit** vanwege het geheugen: per sampleset tientallen tot
  honderden megabytes aan WAV's. Zet het aan in Orgel-instellingen →
  Bijgeluiden → "Toetsmechaniek (klikkend klavier)"; de keuze wordt per
  orgel onthouden en pas actief na het opnieuw laden.
- Hauptwerk-import: ranks met "{P/RP/HW …} Key action noises Attack"
  worden per toets gekoppeld; de klavier-prefix wordt automatisch gematcht
  aan de divisienaam via de prefix in de stopnamen van dat klavier.
- Alleen de aanslag-klik in deze versie; de release-klik bij loslaten
  komt in een vervolg.
- Nieuwe test: `klavier_prefix_komt_uit_stopnamen` controleert dat de
  prefixen P/RP/HW correct worden gematcht aan Pedal, Rückpositiv en
  Hauptwerk.

## [0.7.101] - 2026-10-12

### Registermechaniek nu ook op GrandOrgue-sets
- 0.7.99 bracht het klikken van registers aan en uit, maar werkte alleen
  op Hauptwerk-sets. GrandOrgue-sets (zoals onze eigen testset en vele
  andere) modelleren het mechaniekgeluid als eigen stops met namen als
  `Stop attack noise P Untersatz 32'` en `Stop release noise P Untersatz
  32'`. JM-Orgue koppelt die nu aan de echte stop met dezelfde naam en
  speelt de klik automatisch af bij elke toggle.
- Namen met prefix "Stop attack noise " / "Stop release noise " worden
  gestript tot de bijhorende stop-naam; de pijp van de ruisstop is dan
  het klikgeluid. Blower, ambient en koppel-klikken blijven buiten de
  koppeling (die horen elders).
- Nieuwe test: `go_registermechaniek_matcht_op_stopnaam` (6 fixture-stops,
  controleert zowel de matches als de uitgezette uitzonderingen).

## [0.7.100] - 2026-10-12

### Galm volgt de luisterpositie
- Aan de klaviatuur hoor je bij een echt orgel nauwelijks nagalm: de pijpen
  staan vlak voor je. Een paar meter verderop in het schip wordt de galm
  pas opvallend; achter in de kerk overheerst hij. De luisterpositie-schuif
  (0.7.95) regelt daarom nu mee aan de nagalm-mix: links staat de galm op
  20 % van wat je in de audio-instellingen koos, rechts op 100 %. Een
  organist die de galm uit heeft staan hoort hem nog steeds niet.
- Werkt live via een eenvoudige vermenigvuldiger (`SetReverbPositionFactor`),
  dus geen hoorbare sprong wanneer je de schuif beweegt.

## [0.7.99] - 2026-10-12

### Registermechaniek: het klikken van registers
- Sampleset-makers nemen vaak het klikken van registers op — het geluid
  dat je hoort als een trekker aan of uit gaat. JM-Orgue speelt dat nu bij
  elke registerwissel af: één klik bij aanzetten, een andere bij uitzetten.
  Dat geeft het mechanische gevoel van een echt orgel.
- Hauptwerk-import: de ranks "Stop action noises Attack/Release" worden
  gekoppeld aan de registers via `ControllingSwitchID`. De geteste demoset
  heeft voor elk van zijn 30 registers een attack- en release-geluid.
- Audio-engine: de BackgroundEngine krijgt een one-shot-lijst voor
  eenmalige geluiden. Afspeelde one-shots ruimen zichzelf op na elke
  buffer. Tot 32 tegelijk (preset-wissels met veel registers).
- Volume volgt de bijgeluiden-schuif. Klikken worden standaard op −6 dB
  gespeeld; afgebakende volume-tweaks komen later.
- Nog niet in deze versie: GrandOrgue-import voor de ruisstops
  "Stop attack noise {name}" / "Stop release noise {name}" (die zijn er
  wel in onze eigen testset); dat volgt in een vervolg.
- Nieuwe test: `one_shot_speelt_eenmaal_en_wordt_opgeruimd`.

## [0.7.98] - 2026-10-12

### Speelgoedregisters: Cymbelstern, Vogelsang, Cuculus
- Een Hauptwerk-sampleset kan speelgoedregisters bevatten — klikbare
  effecten die niet aan een toets zitten maar aan een eigen knop (het
  rinkelen van een cymbelstern, een vogel die kwettert, de kuckuck van
  een stokklok). JM-Orgue herkent ze nu bij het laden en toont ze als
  klikbare knoppen in de werkbalk, elk met de naam uit de orgeldefinitie.
- Hauptwerk-regel: pijpen in een rank met "noise" in de naam waarvan de
  switch klikbaar is én standaard uit staat (`Clickable=Y`,
  `DefaultToEngaged=N`). De geteste demoset heeft er drie (Vogelsang,
  Cymbelstern, Cuculus).
- Hergebruikt de BackgroundEngine uit 0.7.97: klikloze fade in/uit,
  loop-afspeel, buiten de registratie om. Standaardgain 0 dB zodat ze
  goed hoorbaar zijn.
- Standen worden per orgel bewaard (nieuw veld `toys_active` in de
  per-orgel-instellingen); bij een orgellaad worden de laatst gezette
  standen hersteld.
- Nieuwe tests: `speelgoed_begint_uit_en_gaat_aan_via_set_toy`,
  `set_toy_matcht_hoofdlettergevoelloos_en_laat_andere_voices_met_rust`.

## [0.7.97] - 2026-10-12

### Bijgeluiden hoorbaar: motor en ambient uit de sampleset
- Doorlopende achtergrondgeluiden uit de sampleset — orgelmotor, blaasbalg
  en ruimtegeluid — zijn nu hoorbaar. Zodra het orgel geladen is loopen
  de bijbehorende WAV-bestanden continu in een eigen sub-engine, naast de
  registratie. Volledig buiten de voice-pool om, dus geen risico op
  stemdiefstal.
- **Motor-knop** in de werkbalk (links van de layout-toggle), zichtbaar
  als de set een blower-opname heeft. Fade in / fade uit van ongeveer 0,3
  seconde, klikloos.
- **Volumeschuif "Volume"** in Orgel-instellingen → Bijgeluiden, met de dB-
  waarde eronder. Beide instellingen worden per orgel bewaard.
- **Hauptwerk-import** herkent nu ook pijpen op switches (zonder Stop
  eromheen), zoals in veel recente sets: NoiseSwitch wordt ambient,
  Blower-switch wordt motor. Speelgoedregisters (Cymbelstern, Vogelsang,
  Cuculus) blijven buiten omdat ze standaard uit staan.
- Zeven lokalisaties bijgewerkt (background.volume, background.motor_on,
  toolbar.motor en motor_title).
- Vier nieuwe tests voor de BackgroundEngine: lege engine, fade in/uit,
  loop wrap, ambient altijd aan, stereo-splitsing.

## [0.7.96] - 2026-10-12

### Bijgeluiden — eerste stap: inventarisatie bij het laden
- Een GrandOrgue-sampleset heeft meestal doorlopende achtergrondgeluiden
  (orgelmotor, blaasbalg of ruimtegeluid). Deze versie herkent die bij het
  laden en toont ze in Orgel-instellingen onder een nieuw blok
  **Bijgeluiden**. Mechaniek per toets of per register (de "stop attack
  noise …" en "key action …") valt daar bewust buiten; die zijn one-shots
  voor een volgende stap.
- Nog niet in deze versie: het continu afspelen, een motor-knop in de
  werkbalk en een volumeschuif. Die komen in 0.7.97. De infrastructuur
  (importherkenning, DTO en teksten in alle zeven talen) staat nu klaar.
- Hauptwerk-sets vullen deze lijst nog niet: hun motor en ambient zitten
  op switches i.p.v. in Stop-objecten, dat vraagt een andere parseerweg
  (ook 0.7.97). De geteste Hauptwerk-demo toont deze lijst nog leeg.
- Nieuwe test: `bijgeluidenherkenning_scheidt_doorlopend_van_mechaniek`.

## [0.7.95] - 2026-10-12

### Luisterpositie-schuif in de werkbalk
- Een sampleset met meer opnameposities (bijvoorbeeld dichtbij, voor de kerk
  en achter in de kerk) toont nu bovenaan het orgelscherm één schuif
  **Luisterpositie** die soepel tussen die posities overblendt. Links staat
  u bij het orgel, rechts helemaal achter in de kerk. Verborgen bij
  samplesets met één positie.
- Alle posities worden standaard geladen; geen vinkjes meer, geen herladen
  om "ook de rear" aan te zetten. De oude vinkjes blijven in
  Orgel-instellingen → Perspectieven staan als noodrem voor een krappe pc;
  een uitgezette positie slaat de schuif over.
- Mengregel: op een merkstreep klinkt precies één positie; tussen twee
  buurposities een equal-power crossfade zodat het midden niet in volume
  terugvalt. De dB-trim per positie in de instellingen blijft gewoon werken.
- Posities op de as volgen de vaste volgorde dry → close → front → rear →
  diffuse → micN; onbekende labels achter in documentvolgorde.
- Per orgel onthouden (nieuw veld `listening_position` in de instellingen,
  oudere bestanden lezen daar 0.0 = dichtbij, dus geen gedragsverschil voor
  bestaande orgels).
- Nieuwe tests voor de as-volgorde, de equal-power crossfade en de
  merkstreep-regel (7 stuks).
- Niet in deze release: MIDI-leren van de schuif als CC (komt later, net
  als de koppeling tussen schuif en galmmix).

## [0.7.94] - 2026-10-12

### Hauptwerk: originele pijptoon van vervangen en hergestemde pijpen
- Een Hauptwerk-sampleset kan voor een kapotte opname het bestand van een
  buurtoon lenen en zet dan de originele pijptoon in de orgeldefinitie. Tot
  nu toe luisterde JM-Orgue daar alleen naar bij een specifieke methodecode;
  de sets van een bekende maker gebruiken een andere code voor hetzelfde
  veld, zodat die "vervangen pijpen" bij ons op de verkeerde toon klonken.
  In de ene demoset ging het bij één register om 54 pijpen; in een andere
  om honderden. Vanaf
  deze versie telt elke gevulde Hz-waarde en komt elke vervangen pijp op
  de echte orgeltoon uit, net als in Hauptwerk — in élke stemming, ook de
  stand "Origineel (zoals opgenomen)". Pijpen waar bestand en originele
  toon exact gelijk zijn (het overgrote deel) klinken bit-identiek aan
  vroeger.
- Als in de instellingen "keep original tuning" (`BaseTuningDeviation`) is
  opgegeven, trekt JM-Orgue nu bovendien naar de originele orgeltoon toe
  (Hauptwerks "Original organ tuning"), niet naar de bestandstoon. Dat
  maakt alleen uit voor sets die beide invullen; voor de rest verandert
  er niets. Formule in `retune.rs` is bijgewerkt met tests.
- Nieuwe tests: `pitchhz_bij_methodecode_1_wordt_opgepikt`,
  `vervangen_pijp_keep_100`, `vervangen_pijp_keep_0`,
  `zonder_origineel_valt_terug_op_oude_formule`.
- Logregel bij het laden: "Hauptwerk originele pijptoon toegepast op N
  pijpen".

## [0.7.93] - 2026-10-06

### Triolen
- Het notenschrift kent nu **triolen**: drie noten in de tijd van twee, als
  achtsten (drie per kwart) of zestienden (drie per achtste), met de haak en
  het cijfer 3 op het blad.
- **Inspelen**: per tel kiest het programma zelf tussen het gewone raster en
  een triool, zoals Finale's "Mix Rhythms". Een triool wint alleen als hij
  duidelijk beter past dan het raster, dus een gewoon gespeelde tel blijft
  gewoon. In achtstenmaten (6/8, 9/8) geen triolen.
- **Stapinvoer en muisinvoer**: de knop **3** in het palet (sneltoets T)
  maakt van een achtste of zestiende een triool; de invoercursor en het
  klikraster (ook in klavar) volgen. Kwart-triolen (drie op een halve) kent
  het blad nog niet; de knop staat dan uit.
- **MusicXML**: triolen gaan mee naar Finale en MuseScore
  (`time-modification` en `tuplet`); bij openen worden triolen van achtsten
  en zestienden exact gelezen, andere groepen (kwintolen, kwart-triolen,
  triolen in een achtstenmaat) blijven benaderd, met de bekende melding.
- **Klavar** zet een 3 naast de balk bij een triooltel.
- Onder de motorkap rekent het blad nu op een drie keer zo fijn raster;
  partituren zonder triolen worden byte voor byte als voorheen geschreven.

### Schuif Ritme weer in de kopbalk
- De schuif heet weer **Ritme** (los ↔ strak) en staat weer in de kopbalk
  naast Opname en Tempo, in plaats van op het tabblad Balken & stemmen. Hij
  bepaalt hoe streng gelijktijdigheid wordt genomen: strak = alleen noten
  binnen 40 ms vormen één akkoord, los = tot een halve rastereenheid. De
  notenwaarden zelf volgen het raster.
- De tip bij Bestand die nog naar de oude schuif verwees is bijgewerkt.
- De knop **Noteren** op de speeltafel draagt geen alfa-aanduiding meer.

## [0.7.92] - 2026-10-06

### Notatievenster: de alfa-melding is weg, een nieuw stuk begint bij de balken
- De gele alfa-melding bovenin het notatievenster is weg: na de reeks
  0.7.82–0.7.91 is het notenschrift nagelopen en doorgetest.
- **Nieuw stuk** opent de wizard meteen op de pagina met de balken, met de
  gebruikelijke orgelindeling klaar: een vioolsleutelbalk voor de
  rechterhand en twee bassleutelbalken, voor de linkerhand en het pedaal.
  Tijdens het inspelen voeden de manualen van het orgel de bovenste balk en
  het pedaal de onderste; op die pagina past u dat per balk aan. Recente
  stukken en **Openen…** staan nu op beide pagina's van de wizard.

## [0.7.91] - 2026-10-06

### Nazorg MusicXML openen
- Een fermate of articulatie op de laatste noot van een overbinding (zoals
  Finale en MuseScore die schrijven) komt nu mee op de samengevoegde noot.

## [0.7.90] - 2026-10-06

### MusicXML-bestanden openen
- Via **Bestand ▸ MusicXML openen…** leest het notatievenster partituren uit
  Finale, MuseScore, Dorico en andere programma's (.musicxml, .xml en
  gecomprimeerd .mxl): balken (een part met twee notenbalken wordt twee
  balken), stemmen, noten en akkoorden, overbindingen, liedtekst,
  aanwijzingen en dynamiek, articulaties, fermates, bogen, haarspelden,
  8va/8vb en herhalingstekens met volta's. Maatsoort, toonsoort, tempo,
  titel en componist komen mee.
- Pagina-opmaak en lettertypen uit het andere programma worden niet
  overgenomen; triolen worden op het raster benaderd, voorslagen en
  stichnoten overgeslagen, en tempo-, maatsoort- en toonsoortwisselingen
  onderweg genegeerd. Wat niet kon, meldt het venster na het openen.
- De eigen MusicXML-export leest weer byte voor byte terug (rondreis-test).

## [0.7.89] - 2026-10-06

### Tekens: fermate, articulaties, bogen, haarspelden en herhalingen
- Op het tabblad **Teksten & tekens** zet u staccato, tenuto, accent, fermate
  en ademtekens op noten: selecteer eerst en klik het teken, of klik het
  teken en dan de noten (Esc stopt). In stapinvoer blijft een teken aan voor
  elke nieuwe noot. Sneltoetsen buiten stapinvoer: S, E, A, F.
- Legatobogen (L), crescendo- en diminuendo-haarspelden (+ en −) en 8va/8vb
  (8, Shift+8) over een selectie van minstens twee noten; nogmaals = weg.
  Bogen hangen aan de noten: ze verhuizen mee en verdwijnen met de noot
  (Ongedaan maken zet ze terug).
- Herhalingstekens met 1e en 2e maal, dubbele streep en slotstreep op de
  maat van de cursor.
- Een noot enharmonisch omspellen (kruis ↔ mol, E ↔ Fes), sneltoets 9.
- Alles gaat mee in het opgeslagen stuk en in de MusicXML (`<notations>`,
  `<accidental>`, `<wedge>`, `<octave-shift>`, `<barline>`); een staccato
  klinkt in de MIDI-export half zo lang. Klavar toont fermates en
  maatstrepen (dubbel, slot, herhaling, volta). Stukken zonder tekens blijven
  byte voor byte gelijk.

## [0.7.88] - 2026-10-06

### Teksten in de partituur
- Op het tabblad **Teksten & tekens** zet u liedtekst onder de noten:
  **Liedtekst typen** aan, klik een noot en typ; spatie of koppelteken gaat
  naar de volgende noot van dezelfde balk en stem, spatie op een lege
  lettergreep maakt een melisma, Backspace op leeg gaat terug, tot drie
  strofen. De tekst staat onder de eerste noot van een akkoord.
- Aanwijzingen boven of onder een balk op de tel van de cursor: tempo,
  expressie, techniek, dynamiek (pp…ff als echte dynamiektekens), oefenletters
  en vrije tekst, met presets; **Getrokken registers overnemen** maakt een
  registratie-aanwijzing van de registers die nu getrokken zijn. Een
  tempo-aanwijzing met een getal (♩ = 72) zet ook het afspeeltempo in de
  MusicXML.
- Titel, componist en ondertitel zijn ook op het tabblad te bewerken; de
  lijst eronder toont alle teksten om ze te bewerken (dubbelklik of ✎), een
  tel te verplaatsen (◄ ►) of te verwijderen (✕). Alles met Ongedaan maken.
- Teksten gaan mee in het opgeslagen stuk en in de MusicXML-export
  (`<lyric>`, `<direction>`); in klavar staan aanwijzingen als label naast
  de balk. Stukken zonder teksten blijven byte voor byte gelijk.

## [0.7.87] - 2026-10-06

### Noten plaatsen met de muis
- In het notenschrift komt een noot in stapinvoer nu op de plek waar u
  klikt: maat, tel en toonhoogte, in de actieve stem van die balk; de
  invoercursor springt erachter. De plek volgt de gekozen nootwaarde (een
  kwart komt op de tel, een achtste op de halve tel) of een inzet die er al
  staat. Shift+klik voegt een noot toe aan het akkoord op die tel. Ook bij
  een andere zoom klopt de plek nu.
- Ctrl+klik breidt de selectie uit; dubbelklik selecteert een heel akkoord
  (de statusregel toont de noten); de **gum** in het palet is nu een
  schakelaar: klik op een noot om alleen die noot weg te halen (Esc zet hem
  uit). Met Shift ingedrukt sleept u een noot horizontaal in de tijd, per
  rastereenheid; met Alt verticaal in halve tonen.
- De rechter muisknop opent een menu met de bewerkingen: duur, transpositie,
  Naar stem, Akkoord splitsen, Noot uit akkoord verwijderen, Verwijderen.
- Een geplaatste noot klinkt kort op de getrokken registers van de divisie
  van de balk (schakelaar **Geluid bij invoer** op het tabblad Invoer; niet
  tijdens een opname, en niet bij invoer vanaf het klavier, dat klinkt al).
- Klavar: Shift+klik voegt een akkoordnoot toe op de aangeklikte tijd,
  Ctrl+klik breidt de selectie uit en de gum werkt er ook.

## [0.7.86] - 2026-10-06

### Meerdere stemmen per balk
- Elke notenbalk heeft nu vier **stemmen**, zoals de lagen in Finale. Kies
  per balk de actieve stem met de knoppen 1–4 in de lagenbalk (of
  Shift+Alt+1..4); opnemen, stapinvoer, klikken en plakken gaan naar die
  stem, en de andere stemmen blijven staan. Vet = de stem bevat noten.
- Stem 1 en 3 krijgen stokken omhoog, 2 en 4 omlaag; elke stem heeft een
  eigen kleur op het scherm (zwart op papier en in de export). Een
  aangehouden noot in de ene stem wordt niet meer ingekort door de andere;
  akkoorden worden per stem gegroepeerd.
- Op het tabblad Balken & stemmen: **Naar stem 1–4** voor de selectie
  (Shift+Alt+↑/↓), **Akkoord splitsen** (hoogste noot naar stem 1, de rest
  naar stem 2) en **Alleen actieve stem** (toets V, andere stemmen
  lichtgrijs).
- Klikken op een noot is nu exact: het blad draagt per noot een sleutel
  (balk, maat, stem, positie, toon), zodat ook gelijke tonen in twee stemmen
  elk hun eigen noot selecteren.
- In een opgeslagen MusicXML komen de stemmen in Finale en MuseScore als
  lagen terecht (`<voice>`, `<backup>`, `<stem>`); opgeslagen stukken van
  vóór deze versie laden met alles in stem 1.

## [0.7.85] - 2026-10-06

### Nieuw ingedeeld notatievenster
- De werkbalk van het notatievenster is ingedeeld in een kopbalk (menu
  **Bestand** met Nieuw, Openen, Recent, Opslaan, Opslaan als, MIDI
  importeren, Exporteren en Afdrukken; titel, opnemen, afspelen, tempo,
  ongedaan maken, weergave, zoom en hulp) en vier tabbladen: **Invoer**,
  **Teksten & tekens**, **Balken & stemmen** en **Afspelen** (Ctrl+1..4).
- Het invoerpalet staat altijd op het tabblad Invoer: alle notenwaarden van
  hele tot 32e, punt, rust, herhaal, kruis/mol/herstellingsteken (blijven
  aan tot u ze uitzet), overbinding en een gum.
- Een zichtbare, knipperende invoercursor laat zien waar de volgende noot
  komt; ↑/↓ kiezen de toon (Shift = octaaf), Enter plaatst, Alt+2–7 past de
  duur van de laatst geplaatste noot aan. De statusregel toont maat, tel,
  toon en balk van de invoercursor.
- Divisies en de klavar-hand per balk staan op Balken & stemmen, samen met
  maatsoort, toonsoort, raster en akkoord-speling; de lagenbalk houdt de
  armed-bol, naam, volgorde en takes.
- De lange hint onderaan is vervangen door een hulpvenster (?) met de
  uitleg en alle sneltoetsen. Cijfertoetsen werken nu op de toetspositie,
  dus ook op een Duitse of Franse indeling.

## [0.7.84] - 2026-10-06

### Partituren opslaan en openen
- Een stuk kunt u nu bewaren als **JM-Orgue partituur** (`.jmscore`) en
  later weer openen, met alle opnamen, balken, handen, routering, kop,
  maatsoort, tempo en weergave. **Opslaan** (Ctrl+S), **Opslaan als…**
  (Ctrl+Shift+S) en **Openen…** (Ctrl+O) staan in de werkbalk; de wizard
  "Nieuw stuk" toont uw recente stukken.
- Een sterretje in de venstertitel en achter Opslaan laat zien dat er
  onopgeslagen wijzigingen zijn; bij sluiten, bij Nieuw en bij Openen wordt
  gevraagd of u wilt bewaren (Opslaan / Niet opslaan / Annuleren).
- Het venster bewaart tussendoor automatisch een reservekopie (niet tijdens
  een opname; wel meteen na Stop) en biedt die na een onverwacht einde aan
  bij de volgende keer Noteren (Herstellen / Verwijderen).
- Het importeren van een MIDI-bestand als extra take heet nu **MIDI
  importeren…**. Een bestand van een nieuwere JM-Orgue wordt geweigerd in
  plaats van verkeerd gelezen; ontbrekende velden uit oudere bestanden
  krijgen hun standaardwaarde.

## [0.7.83] - 2026-10-05

### Nieuw stuk, maatsoorten en een leesbaarder blad
- Met **Nieuw…** (Ctrl+N) begint u een nieuw stuk: titel, componist,
  ondertitel, maatsoort (nu ook 6/8, 2/2 en 3/2), toonsoort, tempo, raster
  en het aantal maten waarmee u start; de maten groeien vanzelf mee zodra de
  invoercursor voorbij de laatste maat komt. Dezelfde wizard verschijnt bij
  het openen van het notatievenster; met **Stuk…** past u het lopende stuk
  aan.
- Een leeg stuk toont lege notenbalken met hele-maatrusten, zodat u meteen
  noten kunt plaatsen; ook lege balken staan op het blad.
- Balken kunt u hernoemen (dubbelklik op de naam), verplaatsen (▲▼) en
  verwijderen (✕, met bevestiging als er noten op staan) — alles met
  Ongedaan maken. "+ Balk" vraagt niet meer om een naam.
- Achtsten en zestienden krijgen waardestrepen, de manualen een accolade, de
  componist en de ondertitel staan op het blad en een lege maat is één
  hele-maatrust, in elke maatsoort. In klavar volgen de telstrepen én de
  waardestrepen de maatsoort (bij 6/8 drie achtsten onder één balk), en ook
  daar staan de gevraagde maten alvast op het blad.
- De metronoom en de tempotest tikken per tel van de maatsoort: bij 6/8 een
  achtste, bij 2/2 een halve.
- MIDI-export schrijft de maatsoort met de juiste noemer; MusicXML-fixtures
  bewust herschreven (accolade, hele-maatrusten, lege balken).

## [0.7.82] - 2026-10-05

### Akkoorden kloppen nu

Noten die bijna tegelijk worden aangeslagen vormen in het notenschrift
voortaan één akkoord, ook als er net een rastergrens tussen ligt; hetzelfde
geldt voor het loslaten. Een noot die langer wordt vastgehouden dan de andere
noten van het akkoord (een liggend akkoord onder een melodie) wordt niet meer
afgekapt maar doorgebonden. De schuif naast de maatsoort heet nu
**Akkoord-speling** en bepaalt hoe ver noten uit elkaar mogen liggen om één
akkoord te zijn. Bij stapinvoer gaat een pedaalnoot nu naar de pedaalbalk en
klinkt hij bij afspelen op het pedaal. Bestaande opnamen kunnen op
randposities iets anders afronden dan voorheen.

## [0.7.81] - 2026-10-05

### Luidsprekerpresets

De presetkiezer van het profiel Speakers kent nu ruim duizend gemeten
luidsprekers, waaronder de ADAM-, Genelec-, Neumann- en Kali-monitoren. De
namen zitten in het programma; de correctie zelf wordt bij het kiezen per
model opgehaald van spinorama.org (project van Pierre Aubert; metingen van
Audio Science Review, Erin's Audio Corner, fabrikanten en anderen), zoals u
hem ook zelf van die site zou halen. Zo'n preset corrigeert de luidspreker,
niet de kamer: onder zo'n 300 Hz bepaalt de kamer het laag. Zonder
internetverbinding blijft de catalogus zichtbaar maar lukt het ophalen niet;
een eenmaal gekozen correctie blijft bewaard.

## [0.7.80] - 2026-10-05

### Equalizer: sterkte, eigen presets, exporteren

Met **Sterkte** schaalt u een correctie van 0 tot 100 % zonder de preset
kwijt te raken; de grafiek toont de volle curve gestippeld en de werkelijke
curve doorgetrokken, en de Auto-voorversterking rekent met de geschaalde
banden. Eigen instellingen bewaart u met **Opslaan als eigen…** als eigen
preset (ook een geïmporteerd bestand komt daar meteen bij) en exporteert u
met **Exporteren…** als tekstbestand in het gangbare AutoEq/Equalizer
APO-formaat of als JSON. Maximaal 32 banden per equalizer. Dit sluit de
equalizer-reeks van 0.7.76 tot 0.7.80 af.

## [0.7.79] - 2026-10-05

### Equalizer als grafiek

Beide equalizers (Klankkleur van dit orgel en de correctie voor hoofdtelefoon
of luidsprekers) tonen nu de samengestelde curve van 20 Hz tot 20 kHz met
genummerde punten die u kunt slepen: links/rechts is frequentie, op/neer is
gain, Shift+slepen of het muiswiel is de breedte. Dubbelklik op een leeg stuk
maakt een nieuwe band op die plek, dubbelklik op een punt zet de gain op nul.
Onder de grafiek staan de banden als knoppen en bewerkt u de gekozen band in
één kaart in plaats van een lange lijst; het toetsenbord doet alles ook
(pijltjes, [ ], 1–9, Delete). Tijdens het slepen hoort u de wijziging direct,
zonder tik. De grafiek rekent met precies dezelfde filters als de audio; dat
wordt in de bouwstraat gecontroleerd tegen de Rust-code, en de gerapporteerde
respons is daarvoor nauwkeuriger gemaakt.

## [0.7.78] - 2026-10-05

### EQ-badge, MIDI-schakelaar en een bewijs door de keten

De profielknop in de hoofdbalk (Speakers / Hoofdtelefoon) toont nu **EQ**
zodra de correctie van het actieve profiel aanstaat, met de presetnaam als
tekst bij de muis; ook op de extra registerschermen. De correctie is als
consoleknop in te leren (MIDI-knop "correctie aan/uit" in het blok zelf en in
de lijst met consoleknoppen). Voor het natrekken van de installatie kan een
sinus op een gekozen frequentie nu dóór de hele keten lopen (beide equalizers
en de begrenzer), zodat een meting met de niveaumeters bewijst dat de
correctie werkelijk in het geluidspad zit; het meetscript
testscripts/eq_sweep.py doet dat automatisch.

## [0.7.77] - 2026-10-05

### Hoofdtelefoonpresets en correctie per uitvoerprofiel

De equalizer heeft nu ingebouwde presets voor ruim vijfhonderd hoofdtelefoons,
gebaseerd op metingen (oratory1990, via het AutoEq-project, MIT-licentie). De
correctie voor uw hoofdtelefoon of luidsprekers hoort bij de uitgang, niet bij
het orgel: ze staat daarom als nieuw blok bij Algemene instellingen →
Audio-uitvoer, geldt voor elk orgel en wisselt mee met het uitvoerprofiel
(Speakers / Hoofdtelefoon). Kies **Preset** en zoek op merk of type; de banden
en de voorversterking worden ingevuld. Een preset corrigeert de frequentiegang
van de hoofdtelefoon, niet uw smaak: elke band blijft daarna instelbaar. Met
**Importeren…** leest u ook presetbestanden in het AutoEq/Equalizer
APO-tekstformaat en presets van andere orgelprogramma's in. De equalizer per
orgel blijft bestaan als **Klankkleur van dit orgel**. Na een wissel van
audio-apparaat staat de correctie meteen weer goed, ook zonder dat het venster
iets hoeft te doen.

## [0.7.76] - 2026-10-05

### Equalizer: steilheid per band, voorversterking

Elke band van de equalizer heeft nu een instelbare steilheid (Q of
bandbreedte in octaven, naar keuze), ook de shelf-banden, die tot nu toe een
vaste helling hadden. Bovenaan staat een voorversterking met een Auto-stand
die precies zoveel wegneemt als de banden samen toevoegen, zodat een
opgehaald laag niet in de begrenzer loopt. Schuiven tijdens het spelen geeft
geen tik meer: de filters houden hun toestand. Bestaande instellingen klinken
onveranderd. De luisterprofielen zijn teruggebracht tot twee: Hoofdtelefoon
en Luidsprekers. Dit is de eerste stap van de equalizer-reeks; de
hoofdtelefoonpresets volgen in de volgende versie.

## [0.7.75] - 2026-10-03

### Afdrukken: alles na de eerste pagina kwam niet mee

Bij het afdrukken van een partituur van meer dan een pagina (klavar of
notenschrift) verdween alles na de eerste pagina: de schermindeling klemde
het document op een vensterhoogte, zodat de afdruk op "1 pagina" bleef staan.
Nu loopt het document bij het afdrukken gewoon door en krijgt elke pagina
haar eigen vel.

## [0.7.74] - 2026-10-03

### Geen hangende pijpen meer bij tutti met koppels

Bij een grote surroundset met tutti en koppels stuurt elke toets tientallen
tot honderden commando's naar de audio. Zodra de wachtrij daarvan vol was,
gingen ook de loslaat-commando's verloren en bleven pijpen klinken tot de
paniekknop. Nu gaat niets meer verloren: wat niet past wordt in volgorde
nagezonden. De audiothread gebruikt bovendien de tijd die in een ronde over
is om meer stemstarts af te handelen, en telt de nagalmstaarten niet meer bij
elke stemstart opnieuw. De paniekknop (Stop) werkt direct, ook bij een volle
wachtrij. Een crescendotrap die een register en een koppel tegelijk bijtrok,
startte dezelfde pijp twee keer en liet hem daarna hangen; dat is verholpen.
De waarschuwing over zware belasting geeft nu een advies dat bij de
buffergrootte past en verschijnt niet meer tijdens het laden.

## [0.7.73] - 2026-10-03

### Klavar: meelopen bij afspelen, vast bereik en sneltoets K

Bij **Afspelen** loopt in klavar dezelfde rode tijdlijn mee als bij het
inspelen en schuift het blad vanzelf door; in notenschrift volgt het blad de
noot die klinkt. Met **Bereik: klavier** krijgen de balken de breedte van het
hele klavier van het geladen orgel, zodat alle pagina's even breed zijn en
het blad tijdens het inspelen niet verspringt (standaard blijft automatisch,
rond de gespeelde noten). De toets **K** wisselt tussen notenschrift en
klavar. De handknoppen L en R staan uit zolang alleen pedaalnoten zijn
gekozen: het pedaal heeft geen hand.

## [0.7.72] - 2026-10-03

### Klavar: balken, manuaalnamen, toonsoort en SVG

Achtsten en zestienden krijgen in klavar per tel één schuine balk door de
stokuiteinden, zoals in de gedrukte uitgaven. Speelt u met beide manualen in
dezelfde hand, dan staat bij een wissel van manuaal de naam van het manuaal
naast de noot. Boven de eerste maat staat het toonsoortteken: een kop op de
grondtoon in een cirkel (majeur) of een ruit (mineur); naast de toonsoort
kiest u nu **majeur** of **mineur**, ook in notenschrift (daar komt het als
toonaard in de MusicXML terecht). **Opslaan als SVG…** bewaart de
klavar-tekening als bestand, met titel, tempo en legenda, te openen in een
browser of tekenprogramma.

Tijdens het inspelen loopt het blad nu mee. In klavar loopt een rode tijdlijn
met de opname mee, ingedrukte toetsen staan er meteen in het grijs (en niet
pas bij het loslaten) en het blad schuift vanzelf door; het papier loopt twee
maten vooruit. In notenschrift springt het blad na elke noot naar de laatst
gespeelde noot.

## [0.7.71] - 2026-10-03

### Noteren in klavar

Het notatievenster toont dezelfde partituur nu ook als **klavar**. Naast de
zoomknoppen staat de keuze **Notenschrift | Klavar**; de app onthoudt wat u
koos. In klavar leest u van boven naar beneden: de lijnen zijn de zwarte
toetsen (twee gestreepte lijnen bij cis' en dis', drie doorgetrokken bij fis,
gis en ais), een open bolletje is een witte toets, een dicht bolletje een
zwarte. Een stokje naar rechts is de rechterhand, naar links de linkerhand;
het pedaal staat op een eigen, smallere balk links. Een noot klinkt tot de
volgende van dezelfde hand; een **v** is het stopteken, een stip betekent dat
een noot nog doorklinkt. Sleutels, toonsoort en voortekens bestaan in klavar
niet.

Per balk kiest u **R**, **L**, **Ped.** of **R+L** met een splitspunt
(standaard: één manuaal krijgt R+L vanaf c', bij meer manualen het eerste
rechts en de rest links); een geselecteerde noot zet u met **← L** en
**R →** of Alt+pijl naar de andere hand. Opnemen, aanklikken, slepen naar een
andere toets, transponeren, stapinvoer (klik op de tijd en de toets),
afspelen en ongedaan maken werken zoals in notenschrift. **Afdrukken / PDF**
zet klavar staand op A4 in kolommen en breekt nooit midden in een maat;
**Opslaan als MusicXML** blijft dezelfde partituur. Een aangehouden toets
verschijnt tijdens het opnemen pas bij het loslaten.

## [0.7.70] - 2026-10-03

### Intern: voorbereiding klavar

De omzetting van een opname naar noten is gesplitst in een gedeeld,
gekwantiseerd model en de MusicXML-opbouw; het notenschrift verandert
daardoor niet (vastgelegd in een regressietest die de uitvoer byte voor byte
met die van 0.7.69 vergelijkt). Elke balk en elke noot kent nu een hand
(rechts, links, pedaal) voor de klavar-weergave die in de volgende versie
komt, nog zonder bediening. Een geïmporteerd MIDI-bestand volgt nu dezelfde
balkindeling als het inspelen, ook als een balk is hernoemd, en een
pedaalbalk wordt ook aan "Pédale" of "Pedał" herkend.

## [0.7.69] - 2026-10-03

### Registertinten: tongwerken rood, vulstemmen blauw

Nieuw in **Sfeer & Layout**: **Registertinten**, standaard uit. Aan: de
letters van elke registerknop (naam en voetmaat) krijgen de kleur van hun
groep, naar Engels gebruik: tongwerken rood, vulstemmen (mengwerken en
aliquoten zoals Quint en Terts) blauw, grondstemmen (alle andere labialen,
ook 4' en 2') in de gewone letterkleur. Het porseleinen plaatje en het gele
plaatje van een getrokken register blijven zoals ze zijn; op dat gele plaatje
wordt de tint zo nodig iets donkerder zodat hij leesbaar blijft, en op een
donker actief-vlak (sfeer Modern) houden getrokken registers hun gewone
letters.
De drie kleuren zijn aan te passen, horen bij de sfeer en gaan mee in eigen
sferen en de export. Koppels, tremulanten en effectregisters krijgen geen
tint. De instelling geldt voor alle schermen.

De groep wordt in de app bepaald uit de voetmaat, het aantal koren, de
mengwerkvlag en een meertalige naamherkenning (Nederlands, Duits, Frans,
Engels, Pools). Daarbij zijn enkele namen rechtgezet: een Dulciana telt niet
meer als tongwerk (ook niet voor de T.A.-koppel), de Engelse tongwerken
Cornopean, Tromba, Ophicleide en Horn worden herkend, en een Kornett met
meerdere koren is een mengwerk. De sorteerlijst (Sorteren op familie) en de
gekleurde rand op de afstandsbediening gebruiken nu dezelfde, meertalige
indeling in plaats van een Nederlandse naamlijst.

## [0.7.68] - 2026-10-03

### De sfeer staat er meteen

De gekozen sfeer uit **Sfeer & Layout** (kleuren en lettertype) verschijnt
nu meteen bij het starten, en ook op extra registerschermen en in het
notatievenster. Tot nu toe stond elk venster op de standaardkleuren tot
Algemene instellingen één keer was geopend; extra schermen kregen de eigen
sfeer helemaal niet. Een wijziging komt binnen een seconde op de andere
schermen aan, ook als u hem op een extra scherm maakt. Een extra scherm dat
tot nu toe met het standaardlettertype was ingesteld, heeft na deze update
misschien één keer **Passend** nodig.

## [0.7.67] - 2026-10-01

### Crescendo automatisch vullen: van zacht naar vol, met koppels

**Auto-fill** in de crescendo-editor (Orgel-instellingen) stelt de trappen nu
op zoals een orgelbouwer een walze opbouwt:

1. eerst per klavier het zachtste 8'-register en in het pedaal een zachte
   16', met de manuaalkoppels en de zwelwerk-pedaalkoppel;
2. dan de zachte 8'-registers, de 4' en de principalen, met de hoofdwerk-
   pedaalkoppel;
3. dan 2' en aliquoten, de manuaal-16' en de mixturen;
4. daarna de kleurregisters en de tongwerken: eerst de zachte (Hobo,
   Kromhoorn), dan de trompetten, dan 4' en 16';
5. in de laatste trap 32'-tongen en chamades.

Manualen en pedaal groeien daarbij samen. De stappen zijn half verdeeld op
aantal registers en half op geschatte sterkte: geen trappen waar je niets
hoort, en geen grote sprong bij de luide registers. Tremulanten, zwevingen
(Voix céleste, Unda maris), Vox humana en effectregisters (Zimbelstern,
klokken) komen er nooit in. Twee helften van een register (Bas/Discant)
komen in dezelfde trap.

Het hoofdmanuaal herkent de app aan de naam (Hoofdwerk, Hauptwerk, Great,
Grand-Orgue …), anders is het het grootste manuaal zonder zwelkast. Koppels
gaan alleen naar het hoofdmanuaal en naar het pedaal, nooit twee wegen naar
hetzelfde klavier. Bijzondere koppels uit een sampleset (Unison Off, melodie-
en baskoppels) worden nooit aangezet; een Unison Off zou het klavier
stilzetten.

Naast de knop staan vier opties, die per orgel worden onthouden:

- **Koppels meenemen** (standaard aan);
- **Kleurregisters** (Sesquialter, Cornet, Terts), laat in de opbouw
  (standaard aan);
- **32'-tongen en chamades**, alleen in de laatste trap (standaard aan);
- **Octaafkoppels in het tutti** (standaard uit, want het kost veel
  stemmen).

Staat er al iets in de trappen, dan vraagt Auto-fill eerst of het vervangen
mag. Daarna verschijnt **Ongedaan maken**, waarmee de vorige tabel
terugkomt. De volgorde hangt niet meer af van hoe je de registers op het
scherm hebt gesorteerd.

## [0.7.66] - 2026-10-01

### Mengwerken tonen het aantal koren

Onder de naam van een mengwerk (Mixtuur, Scherp, Cymbel, Sesquialter, Cornet,
Plein-jeu …) staat nu het aantal koren, zoals organisten dat schrijven:
**"4 st."** of **"4-6 st."**. Tot nu toe stond daar een voetmaat, vaak 8', en
die zegt bij een mengwerk niets.

- De schrijfwijze volgt de taal: Nederlands "4 st.", Duits "4fach", Engels,
  Frans, Spaans, Italiaans en Pools met Romeinse cijfers ("IV").
- Het aantal komt uit wat de bouwer of producent zelf schreef: de
  registernaam. Daar staat het in allerlei vormen in ("IV Rks", "III",
  "2 fach", "4-5f.", "4st", "4 sterk", "IV rangs"); die worden allemaal
  herkend. Het aantal gaat daarbij uit de naam, zodat het er niet dubbel
  staat: "Mixtur major 4-5f. 2 2/3'" wordt **Mixtur major** met eronder
  **4-5 st. 2 2/3'**.
- Bij eigen opnamen met JM-Rec komt het aantal uit het bestand dat JM-Rec naast
  de orgeldefinitie schrijft. Daar stond bij een Mixtuur en Cornet tot nu toe
  8', omdat de export van de definitie het aantal kwijtraakte.
- Staat er geen aantal in de naam, dan blijft de voetmaat staan. Bij
  Hauptwerk-sets is dat nu de voetmaat van de laagste toets (zo noteer je een
  mengwerk ook), in plaats van die van een willekeurige pijp, en een
  toevalswaarde van halverwege een repetering (zoals 0.19') wordt niet meer
  getoond.
- Een los Romeins cijfer telt alleen bij een mengwerk. Zo blijven namen als
  "Prestant II" of "Voix céleste II" en Italiaanse intervalnamen ("Ottava XV")
  gewoon staan.
- In de platte stand van de knoppen (naam en regel naast elkaar) staat bij een
  mengwerk alleen het aantal, zodat de naam leesbaar blijft.
- De afstandsbediening toont het aantal ook, in de taal van de telefoon.
- Bij sorteren op voetmaat komen mengwerken na de 2'-registers in plaats van
  tussen de 8'-registers.

Het windmodel gebruikt hetzelfde aantal voor het windverbruik van een
mengwerk. "Mixtur 2 fach" telde daar tot nu toe als vier koren.

## [0.7.65] - 2026-10-01

### Volumeschuif in de setzerbalk

Rechts in de setzerbalk staat nu een schuif voor het hoofdvolume. Die balk
blijft ook in de speeltafelmodus (volledig scherm) zichtbaar, dus het volume
is voortaan aan de speeltafel zelf te regelen. Tot nu toe kon dat alleen in
Orgel-instellingen > Master of op de afstandsbediening.

Het is hetzelfde volume als op die twee plekken: per orgel, van -40 tot +6 dB,
standaard -6 dB.

- **Dubbelklik** (of dubbeltik) op de schuif of de waarde zet hem terug op
  -6 dB.
- **Scrollwiel** boven de schuif: 1 dB per klik.
- **Pijltjestoetsen** als de schuif de focus heeft: 1 dB per stap.

Past de schuif niet in de balk (smal extra scherm, aanraakscherm, veel
crescendotrappen), dan wordt het een compacte knop met de waarde erop. Een tik
opent de schuif erboven, met een knop om terug te gaan naar -6 dB. Of de schuif
past, wordt gemeten, niet geschat.

### Alle schuiven lopen gelijk, en het volume wordt meteen bewaard

- Verander je het volume ergens (hoofdscherm, extra scherm, instellingen of
  afstandsbediening), dan lopen alle schuiven in alle vensters mee. Een extra
  scherm volgde een wijziging van de afstandsbediening tot nu toe niet, en een
  nieuw geopend extra scherm toonde soms nog de laatst bewaarde waarde in
  plaats van de huidige.
- Een volumewijziging wordt nu meteen bewaard. Tot nu toe kwam het volume pas
  in de instellingen van het orgel bij de volgende registratiewijziging of bij
  het afsluiten, en bij een stroomstoring was de nieuwe stand weg.

### Geen tik meer bij een sprong in het volume

Het hoofdvolume glijdt nu in ongeveer 15 ms naar de nieuwe waarde in plaats
van in één keer te springen. Een klik ver op de baan van de schuif (van -6 naar
+6 dB) gaf anders een hoorbare tik. Staat het volume stil, dan klinkt alles
precies als voorheen.

### F11 en Escape werken ook als een schuif de focus heeft

Na één tik op een schuif of een vinkje deden F11, Escape en F1 tot F3 niets
meer, tot je ergens anders klikte. Die toetsen wijken nu alleen nog voor echte
tekstvelden.

### Setzerbalk op een smal scherm

Paste de setzerbalk niet in de breedte, dan viel de rechterkant (geheugenbanken,
crescendo-aanduiding) stil buiten beeld. Nu kun je de balk opzij vegen, of
shift + scrollwiel gebruiken. De volumeknop blijft daarbij altijd rechts in
beeld.

## [0.7.64] - 2026-10-01

### Volledig scherm ook voor de extra registerschermen

De speeltafelmodus uit 0.7.61 werkt nu ook op elk extra registerscherm: met
de knop **Volledig scherm** in de werkbalk van dat scherm, of met **F11**
terwijl dat scherm actief is. Het scherm vult dan de monitor waar het op
staat, met alleen de registers en de setzerbalk, en bovenin dezelfde smalle
strook als op het hoofdscherm: **Balken**, **Volledig scherm uit** en
**Afsluiten**.

- Elk scherm gaat apart aan en uit. Op een speeltafel met meerdere monitoren
  zet je elk scherm één keer op volledig scherm; dat wordt per scherm (en per
  orgel) onthouden, en na een herstart komt elk scherm er vanzelf weer zo op.
- **Escape** zet op een extra scherm alleen volledig scherm uit.
- **Balken** haalt de werkbalk van dat scherm terug, als laag over de
  registers. Staat op dat scherm ook de hoofdbalk aan, dan komt die mee.
- In de instellingen staat de hoofdbalk er op volledig scherm altijd, ook als
  hij op dat scherm normaal uit staat. Zonder titelbalk is dat de weg terug.
- **Afsluiten** stelt eerst dezelfde vraag als op het hoofdscherm, en die
  vraag verschijnt vóór het scherm op volledig scherm.

Bij het herstarten zet het programma een scherm eerst op zijn eigen monitor
en pas daarna op volledig scherm. Is die monitor er niet (uitgezet, of bij het
opstarten van de speeltafel nog niet actief), dan opent het scherm als gewoon
venster in plaats van schermvullend over het hoofdscherm. De wens blijft
bewaard voor de volgende keer.

Volledig scherm wordt nooit als vensterstand bewaard: wie het uitzet, krijgt
het scherm terug op precies de plek en maat van daarvoor. Dat was in 0.7.61
bij het hoofdscherm al zo; dezelfde bescherming zit nu ook in het opslaan,
het sluiten en het herstellen van extra schermen.

Getest op Windows. Op macOS en Linux is volledig scherm voor meerdere vensters
tegelijk niet nagelopen.

## [0.7.63] - 2026-10-01

### Elk scherm zijn eigen knopmaat

De knoppen − en + voor de breedte en de hoogte van de registerknoppen, en
**Passend**, werken nu per scherm. Tot nu toe deelden het hoofdscherm en alle
extra registerschermen één knopmaat per orgel: maakte je de knoppen in een
klein extra scherm passend, dan werden ze binnen een seconde ook in het
hoofdscherm zo klein, en andersom. Nu onthoudt elk scherm zijn eigen maat, per
orgel.

Na de update houdt elk scherm de maat die het had. Een extra scherm dat voor
het eerst opengaat, begint met de maat van het hoofdscherm. De vorm van de
knoppen (rond of rechthoekig) blijft voor alle schermen van een orgel gelijk.

Hiermee vervalt bewust het meelopen van de knopgrootte tussen schermen dat in
0.7.0 was ingevoerd.

Kleine bijvangst: een orgel waarvoor nog geen knopbreedte is bewaard, begint
nu op de standaardbreedte in plaats van op de breedte van het orgel dat
daarvoor open stond.

## [0.7.62] - 2026-09-30

### Ronde registerknoppen starten niet meer als ovaal

Wie ronde registerknoppen had gekozen, zag ze bij elke start eerst als ovalen.
Pas na een klik op **Recht** of **Rond** werden het weer cirkels. Bij het
laden van de voorkeuren van een orgel kreeg de knop wel de ronde vorm, maar
hield hij nog de vaste hoogte van de rechthoekige knop. Die voorkeuren worden
nu geladen nadat het scherm klaar is met bijwerken, zodat vorm en maat
meteen bij elkaar passen.

### Ronde knoppen in de kolommenweergave

In de weergave waarin de werken naast elkaar staan, konden ronde knoppen
uitgroeien tot enkele reuzencirkels. De breedte van een werk werd berekend met
de tussenruimte en de hoogte van de rechthoekige knop. Ronde knoppen staan
verder uit elkaar en zijn even hoog als breed, dus paste er een kolom minder
in dan berekend, en de kolom die overbleef rekte uit tot de volle breedte. De
berekening houdt nu rekening met de vorm. **Passend** werkt daardoor ook met
ronde knoppen.

## [0.7.61] - 2026-09-30

### Speeltafelmodus: volledig scherm met alleen de registers

Op een vaste speeltafel wil je niets anders zien dan de registers. Met de knop
**Volledig scherm** in de werkbalk — of **F11** — vult de app het hele scherm:
geen titelbalk, geen Windows-taakbalk, geen hoofdbalk, werkbalk of statusbalk.
Wat overblijft zijn de werken met hun registerknoppen, de koppelbalk en de
setzerbalk.

Bovenin staat één smalle strook met drie knoppen:

- **Balken** haalt de hoofdbalk en de werkbalk tijdelijk terug. Ze schuiven
  óver de registers heen in plaats van ertussen, zodat de indeling eronder niet
  verspringt. Nog een keer drukken en ze zijn weer weg.
- **Volledig scherm uit** zet het venster terug op de maat en plek van
  daarvoor.
- **Afsluiten** doet hetzelfde als de knop in de werkbalk: bevestigen, opslaan
  en de computer uitzetten.

Het is een zichtbare strook en geen verborgen rand waar je met de muis naartoe
moet: op een aanraakscherm bestaat zweven niet. Op een aanraakscherm wordt de
strook vanzelf hoog genoeg om met de vinger te raken.

**Escape** zet volledig scherm uit; pas een tweede Escape gaat naar de
bibliotheek, zodat de organist nooit met één verkeerde toets midden in het spel
daar belandt. In de bibliotheek en de instellingen staan de balken er gewoon —
anders kom je er niet meer uit.

De app onthoudt de modus: stond hij aan bij het afsluiten, dan start hij er de
volgende keer weer in, op het scherm waar het venster stond. Het schermvullende
formaat wordt nooit als vensterstand bewaard; wie volledig scherm uitzet komt
terug op de eigen maat.

### Vertalingen bijgewerkt

Drie teksten gingen nog in elke taal in het Nederlands de deur uit:

- **De beschrijving en de kanttekening bij de downloadbare sampleset** in de
  bibliotheek. Die staan in het manifest op GitHub, niet in de app, en hebben
  nu vertalingen in alle zeven talen. De Nederlandse velden blijven staan,
  zodat oudere versies van de app ze ook nog kunnen lezen.
- **"Samples laden"** tijdens het laden van een orgel. Die tekst kwam
  kant-en-klaar uit het binnenwerk van de app.
- **De uitleg bij een gesloten Hauptwerk-set** (opnamen in het .hbw-formaat,
  dat alleen Hauptwerk zelf kan afspelen). Die melding draagt nu een code die de
  app herkent en in de gekozen taal toont.

De rest van de interface en de pagina van de afstandsbediening waren al volledig
vertaald; dat is bij deze ronde nog eens nagelopen. Technische foutdetails uit
het binnenwerk (bestand niet gevonden, leesfout) blijven Nederlands.

## [0.7.60] - 2026-09-29

### Op Linux werd nooit een update aangeboden

De bouwtaak voor Linux maakt wel degelijk een handtekening bij de AppImage —
in het logboek van 0.7.59 staat letterlijk "Finished 3 updater signatures" —
maar die kwam nooit op de release terecht. De uploadregel noemde `*.AppImage`,
en die vangt `*.AppImage.sig` niet. Windows en macOS noemden hun
handtekeningen wél apart.

Zonder die handtekening kon het script dat `latest.json` samenstelt er niets
mee, en dat script kende Linux sowieso niet: het koos alleen de Windows- en
macOS-bestanden. Het gevolg was dat `latest.json` geen `linux-x86_64` had, dat
de updater daar zijn platform niet vond, en dat er dus niets gemeld werd. Wat
er overbleef was de terugvalroute: een balk met een knop naar de
downloadpagina, maar geen bijwerken met één klik.

De handtekening gaat nu mee, wordt net als de andere met minisign gecontroleerd
vóórdat `latest.json` ontstaat, en er komt een `linux-x86_64` in het manifest.

**Eén grens blijft, en die is van Tauri zelf:** automatisch bijwerken kan op
Linux alleen bij de AppImage — de updater vervangt het bestand waar de app uit
draait. Wie met de `.deb` installeert houdt de melding met de downloadknop.

### "Deze kopie draait vanaf …" in Algemene Instellingen

Bij een melding dat het bijwerken op Windows wél lijkt te lukken maar het oude
versienummer blijft staan, is er meestal maar één oorzaak: er staan twee kopieën
op de computer. Een update schrijft altijd naar de installatiemap van de
huidige gebruiker. Wijst uw snelkoppeling naar een ándere kopie — een oudere
installatie voor de hele computer, of een map die ooit is gekopieerd — dan
start die snelkoppeling daarna gewoon weer de oude.

Onder Over & feedback staat nu het volledige pad van de draaiende kopie, en als
dat niet de geïnstalleerde is een waarschuwing met beide paden erbij. Daarmee is
in één oogopslag te zien wat er aan de hand is.

Ter controle is de Windows-route zelf nagelopen op een echte installatie: van
0.7.56 naar 0.7.59, dezelfde map, register bijgewerkt, app opnieuw opgestart.
Daar mankeert niets aan.

## [0.7.59] - 2026-09-29

### De kolommenweergave is nu rechttoe rechtaan

Bij een set met veel werken oogde de verdeling willekeurig: het ene werk had
bredere registerknoppen dan het andere, en onderin bleef ruimte leeg. Dat kwam
door twee dingen, en geen van beide was opzet.

**De knoppen van een smal werk werden breder.** Elk werk kreeg een stuk van de
breedte naar rato van het aantal registers, en een kolommenband rékt zijn
kolommen op tot de band vol is. Een werk dat net niet genoeg ruimte kreeg voor
een tweede kolom stopte die ruimte dus in bredere knoppen — vandaar dat de
chamade van tien registers forsere knoppen had dan het hoofdwerk van dertien.

Nu is een kolom precies één knop breed en is een werk precies zo breed als het
aan kolommen nodig heeft. Alle registerknoppen op het scherm zijn even breed.
Wat er aan ruimte overblijft gaat als gelijke tussenruimte tússen de werken,
niet in de knoppen.

**De laatste kolom bleef half leeg.** De kolommen werden één voor één
volgemaakt: bij twintig registers in twee kolommen stond er elf in de eerste en
negen in de tweede, met een gat onderin. Ze worden nu gelijk verdeeld — bij
twintig registers in drie kolommen dus zeven, zeven en zes.

## [0.7.58] - 2026-09-29

### Een grote sampleset past nu op een klein scherm

Bij een set met bijna negentig registers over zes werken bleef op een 15-inch
scherm een flink deel van de registers onzichtbaar. Dat had één hoofdoorzaak en
twee bijkomende.

**De knop kon wel smaller, maar niet lager.** De maatknop in de werkbalk zette
alleen de breedte; de hoogte stond vast op 56 pixels. Op een klein scherm is de
hoogte juist de schaarse richting — en een rij was daardoor altijd even hoog,
wat je ook instelde. Er staat nu een tweede maatknop naast, voor de hoogte.
Onder de veertig pixels gaan naam en voetmaat naast elkaar staan in plaats van
onder elkaar, zodat een lage rij leesbaar blijft.

**De werken deelden de breedte gelijk.** In de kolommenweergave kreeg een werk
met twintig registers evenveel ruimte als een werk met tien: de eerste liep
over, de tweede hield ruimte over. Elk werk krijgt nu precies zoveel breedte
als het aan kolommen nodig heeft.

**Nieuwe knop "Passend".** Die zoekt zelf de rustigste knopmaat waarbij alles
tegelijk in beeld staat, schakelt zo nodig over naar de kolommenweergave, en
laat de instelling met rust als het al goed staat. Hij rékent niet maar méét:
na elke stap wordt gekeken of er ergens nog een schuifbalk zit. Past het echt
niet, dan zegt hij hoeveel registers buiten beeld blijven in plaats van te
doen alsof.

Drie dingen zaten dat meten in de weg. De registerknop had een overgang op
*alle* eigenschappen, dus ook op zijn maten: na een wijziging was de knop een
tiende seconde onderweg en werd steeds de oude maat gemeten. De overgang loopt
nu alleen nog over kleur en schaduw, waar hij voor bedoeld was. Het orgelscherm
mocht breder worden dan het venster — een flexibele kolom zonder ondergrens
groeit mee met zijn inhoud — waardoor de laatste divisie zonder schuifbalk
buiten beeld viel en een meting altijd "past" zei; dat laatste is ook los van
deze knop een echte fout, want zo verdween er stilletjes een werk uit beeld bij
een sampleset met veel werken. En de terugmelding stond in de werkbalk, zodat
die bij een smal venster anders afbrak zodra de melding verscheen — waarna de
zojuist uitgerekende maat niet meer klopte. De melding zweeft nu boven het
scherm.

**Hoofdbalk en statusbalk kunnen uit.** Dat scheelt zo'n negentig pixels
hoogte. Losse registerschermen konden dat al; het hoofdvenster nu ook. In de
bibliotheek en de instellingen blijft de balk staan — anders kom je er niet
meer uit.

Verder: een registernaam die niet past wordt nu aan het eind afgekapt met een
beletselteken in plaats van aan beide kanten te worden afgesneden, en de
volledige naam staat in de tooltip. De krimp voor lange namen werkt voortaan
als factor, waardoor de lettergrootte uit Sfeer & Layout ook voor die namen
geldt. Bij een smal venster breekt de werkbalk af naar een tweede regel in
plaats van de laatste knoppen buiten beeld te duwen.

### De volgorde van de werken blijft staan

Op het hoofdscherm was de volgorde van de werken niet te onthouden. Sterker
nog, hij was alleen te veranderen als neveneffect: een werk uitzetten en weer
aanzetten zette het achteraan. Na een herstart stond alles weer zoals het
orgel het aanlevert.

Nu sleep je de werkknoppen in de werkbalk op volgorde, en die volgorde blijft
staan — per orgel, net als de volgorde van de registers binnen een werk. Ook
welke werken je toont blijft bewaard. De knoppenrij staat in dezelfde volgorde
als het scherm, met de uitgezette werken achteraan, en er komt een knop
"Volgorde terug" bij zodra je zelf iets hebt verschoven. Komt er na een
herimport een werk bij dat nog niet in de bewaarde volgorde staat, dan
verschijnt het achteraan in plaats van te verdwijnen.

De koppelbalk en de afstandsbediening volgen dezelfde volgorde, zodat de
telefoon laat zien wat de speeltafel laat zien.

## [0.7.57] - 2026-09-26

### Het programma mag vrij worden doorgegeven

De licentie stond op alle rechten voorbehouden, ook voor het programma zelf.
Dat is nu gesplitst.

**Wat mag.** JM-Orgue gebruiken en installeren op zoveel computers als u wilt,
thuis of in een kerk, particulier of in een organisatie. En het doorgeven: aan
anderen geven, op een website zetten, op een USB-stick meenemen, in een
kerkelijke of muzikale kring verspreiden. Daar is geen toestemming voor nodig
en het kost niets.

Drie voorwaarden horen erbij. U geeft de officiële installer ongewijzigd door,
u vraagt er geen geld voor, en de licentie gaat mee met de naam van de auteur
intact.

**Wat niet mag.** Verkopen, verhuren of tegen betaling aanbieden als onderdeel
van iets anders. De installer uitpakken, na-bouwen of terugvertalen. En de
broncode kopiëren, wijzigen of in andere software opnemen — die staat hier nog
steeds uitsluitend ter inzage.

Er staat nu ook bij dat samplesets níet onder deze licentie vallen. Daarvoor
gelden de voorwaarden van wie ze gemaakt heeft.

De regel onder Over in de app is meegegaan, in alle zeven talen.

### De bibliotheek lijnt weer uit

De tussenkoppen in de orgelbibliotheek stonden links buiten de kaarten die
eronder horen: de koppen op nul, het kaartenraster op een marge. Dat viel pas
op toen er een blok bij kwam dat altijd zichtbaar is. Koppen, uitleg en
verwijzingen staan nu op dezelfde lijn als de kaarten.

## [0.7.56] - 2026-09-26

### Er is nu ook een installer voor Linux

De vraag was waarom die er niet was. Het antwoord bleek twee lagen te hebben,
en de onderste was vervelender dan de bovenste.

**De bovenste laag.** De bouwstraat had eenvoudigweg geen Linux-taak. Alleen
Windows en macOS. Dat terwijl de app op Linux al bouwde, startte en geluid
maakte — er is een aparte controle die dat elke keer aantoont. Er is nu een
bouwtaak bij die een `.deb` en een `.AppImage` maakt en aan de release hangt.

**De onderste laag, en die raakt ook macOS.** Drie plekken in de code zetten
élke schuine streep in een pad onvoorwaardelijk om in een backslash. Op
Windows mag dat: daar werken beide tekens en houdt één notatie de bibliotheek
schoon. Op Linux en macOS is de backslash een gewoon teken in een bestandsnaam,
dus `/home/orgel/Orgels` werd `\home\orgel\Orgels` — één naam die niet
bestaat.

Daardoor kon **de macOS-versie die bij elke release meeging geen enkel orgel
openen**. Hij startte, opende een venster, maakte audio, en verder niets. De
platformcontrole in de bouwstraat kon het niet zien: daar staat geen sampleset
en is de bibliotheek leeg.

Het zat op negen plekken: de twee laadwegen, de bibliotheek die bij élke start
alle opgeslagen paden omzette (en dat ook terugschreef naar schijf), en zes
vergelijk-sleutels. Bij die laatste zat nog een tweede fout: ze maakten alles
klein, en op Linux zijn twee mappen die alleen in hoofdletters verschillen
écht twee mappen — die vielen dus samen en één ervan verdween uit de
bibliotheek.

Het goede patroon stond al in dezelfde code, maar werd op één plek gebruikt.
Daar zijn nu twee gedeelde hulpfuncties van gemaakt die overal worden
aangeroepen. Een bibliotheek die op Linux of macOS met een oudere versie is
weggeschreven wordt eenmalig hersteld, en alleen wanneer het herstelde pad ook
werkelijk bestaat — een backslash mág immers in een Unix-bestandsnaam staan.

De unittest die de fout vastlegde gold onbedoeld voor alle platformen. Die is
nu platformbewust, met een nieuwe test ernaast op de hulpfuncties zelf.

### Downloadlinks die blijven werken

De installers dragen het versienummer in hun naam, dus een vaste link ernaartoe
was na elke release dood. Naast de versienaam hangt er nu een kopie zonder
versie aan elke release: `JM-Orgue-setup.exe`, `JM-Orgue.msi`, `JM-Orgue.dmg`,
`JM-Orgue.deb` en `JM-Orgue.AppImage`. De zelf-updater raakt die niet; die
blijft de versienamen gebruiken.

### Een startpagina die vertelt wat dit is

De oude was 27 regels en begon met "een app voor Windows", terwijl er al een
macOS-versie meeging. Er staat nu wat het programma is, een downloadtabel per
systeem met links die vanzelf naar de nieuwste versie wijzen, welke soorten
samplesets werken en welke gesloten formaten niet, wat de app doet en wat je
ervoor nodig hebt. De notatie staat er eerlijk bij als alfa.

### De bibliotheek is eerlijker over de eigen sampleset

De set die je vanuit de app kunt downloaden komt uit de tijd dat JM-Rec nog in
zijn eerste fase zat. Hij speelt, maar klinkt niet zoals het kan. Dat staat er
nu bij, zowel op de downloadkaart als op de kaart van een al geïnstalleerde
set. Onderaan de bibliotheek staan twee verwijzingen naar makers die vrij te
gebruiken sets aanbieden.

### Opgeruimd

Interne stukken staan niet meer in de publieke broncode: plannen, rapporten,
onderzoeken, de code-audit, het archief en het marketingmateriaal. Wat blijft
is ontwikkeldocumentatie. Het e-mailadres is overal weg, ook uit de licentie
en uit de plug-in; verzoeken lopen via de issues.

## [0.7.55] - 2026-09-23

### De tremulant van een Hauptwerk-set komt nu mee

Sommige Hauptwerk-sets hebben echte tremulant-opnamen aan boord, maar JM-Orgue
deed er niets mee. De tremulantknop stond er bij die orgels niet eens.

**Hauptwerk kent twee manieren om een tremulant-opname vast te leggen**, en
JM-Orgue las er maar één. De ene zet de opname als tweede laag óp de pijp:
elke pijp draagt zijn droge én zijn tremulant-versie. Dat werkte al. De andere
maakt er een áparte rang van, met "tremmed" in de naam, waar een schakelaar
het register naartoe zet. Die weg lag stil, en daarmee bleven die sets stom
bij het aanzetten van de tremulant.

Beide wegen komen nu op dezelfde plek uit, zodat de rest van de keten niet
hoeft te weten waar de opname vandaan kwam. Op de drie geteste sets levert dat
respectievelijk 16, 22 en 7 registers met echte tremulant-opnamen op, verdeeld
over twee tot drie klavieren per orgel.

Er zat nog een tweede drempel: in een gecomprimeerde orgeldefinitie heet dat
veld `p` en dat werd niet vertaald. Het staat maar bij een handvol registers
(in één set 32 van de 201), dus op dekking valt het niet te vinden. Het
kenmerk is een ander: het wijst naar rangen die nérgens gewoon gespeeld
worden. Dat zijn precies de tremulant-rangen.

### De centrale c van een bas/discant-register was weg

Bij een register dat in een bas- en een discanthelft is gesplitst liep de
bashelft tot en met de c' en de discant vanaf de cis'. Die c' ontbrak.

De oorzaak is de standaardwaarde weer. Een weggelaten MIDI-noot betekent 60,
en juist die pijp is bij de bashelft de laatste. JM-Orgue bepaalde het
toetsbereik van een rang vóórdat die standaardwaarde was ingevuld, dus telde
de rang 24 pijpen in plaats van 25 en hield het register op bij de b. Nu wordt
de standaardwaarde eerst afgeleid en dan pas geteld.

Dat raakt elk register waarvan de laatste toets de c' is.

### De aanduiding vóór de registernaam gaat er nu altijd af

In 0.7.54 gingen "Pos:" en "Pd " er al af, maar sets zetten er ook wel een
klaviernummer voor ("4 Gedekt 8") of een afkorting van twee letters. Die
bleven staan.

Dat is één regel geworden voor allebei: een kort woord of een enkel cijfer
vóór de naam is een aanduiding wanneer de hele divisie hetzelfde draagt. Aan
één naam alleen zie je dat niet — "4" kan een voetmaat zijn en "Sub" het begin
van een naam. Pas over de hele divisie is het te zien.

En er moet een naam overblijven die met een letter begint. Daardoor houdt
"1 1/3 Quint" zijn voetmaat en blijft een divisie van "Sub 16" en "Sub 8"
heel.

De oude regel die een afkorting tegen de divisienaam legde is vervallen. Die
gaf willekeur: bij een divisie met een bas- en een discanthelft verdween de
ene afkorting wél en de andere niet, puur omdat zijn letters toevallig in de
divisienaam voorkwamen. Nu blijven ze allebei staan, en dat is ook de
bedoeling: ze zeggen welke helft van de splitsing je voor je hebt.

### Nagemeten

Op drie echte sets, met elk sample-pad gecontroleerd op schijf: 20.168, 14.016
en 3.720 opnamen, geen enkele ontbrekend.

En op het draaiende orgel, met tien registers van een gesplitste divisie
getrokken (vijf bashelften en vijf discanten):

| toets | stemmen | piek |
|---|---|---|
| 58 (ais) | 5 | 0,1607 |
| 59 (b) | 5 | 0,1438 |
| **60 (centrale c)** | **5** | **0,1149** |
| 61 (cis') | 5 | 0,1343 |
| 62 (d') | 5 | 0,1171 |

De tremulant zelf, aan tegen uit op hetzelfde register: piek 0,0271 tegen
0,0209, gemiddeld 0,0187 tegen 0,0155.

Verificatie in code: drie nieuwe unittests — het gedeelde voorvoegsel (cijfer,
afkorting, dubbele punt, en de gevallen die moeten blijven staan), de
tremulant-rang die aan zijn eigen rangen herkend wordt, en de weg van
tremmed rang naar tremulant-opname.

### Goed om te weten

De tremulant-opnamen worden bij het laden meegenomen, dus een set met veel
tremmed registers vraagt meer werkgeheugen. Bij de grootste geteste set gaat
het om ruim een vijfde meer opnamen. Op 32 GB wordt dat krap; één perspectief
van die set vulde al ruim 20 GB.

## [0.7.54] - 2026-09-23

### De registerknoppen lezen weer als registerknoppen

Bij een Hauptwerk-import stond er te veel op de knop. Twee dingen die er al
naast stonden, stonden er ook nog eens op.

**De divisieaanduiding is weg.** Sets zetten er vaak een kort woord voor:
"Pos: Prestant 8", "Pd Bourdon 16", "RW Fluit 2". Boven de kolom staat al
welke divisie het is. JM-Orgue herkende zo'n aanduiding tot nu toe aan een
vaste lijst afkortingen, en die dekte "PED " en "GO " wel maar "Pos:" en "Pd "
niet. Zo'n lijst is nooit af, dus nu wordt de divisienaam zelf gebruikt.

**De voetmaat staat er nog maar één keer.** Onder elke knop staat de voetmaat
al. Hauptwerk-sets schrijven hem meestal kaal achter de naam ("Gedekt 8",
"Sifflet 1 1/3") of met een voetwoord ("Bourdon 16 Fuß"), en JM-Orgue zocht
alleen naar de vorm mét voetteken ("Gedekt 8'"). Daardoor bleef hij staan en
kwam hij er eronder nog een keer bij. Nu wordt ook de kale vorm herkend, met
breuken en met voetwoord.

Alleen wanneer het achter de naam dezelfde voetmaat is als het register
werkelijk heeft. "Mixtuur 4" op een 2'-rang houdt dus zijn 4: dat zijn koren.

**En die voetmaat klopte niet altijd.** Bij het opruimen viel op dat een
register dat zijn rang een octaaf hoger aanspreekt de voetmaat van de rang
kreeg in plaats van die van zichzelf: "Fluit 4" met "8'" eronder. De sprong
telt nu mee, zodat een 16'-rang die een octaaf hoger wordt aangesproken als 8'
op de knop staat en een kwint hoger als 5 1/3'.

Dat is uitdrukkelijk alleen het opschrift. Het hertemperen blijft rekenen met
de voetmaat van de rang zelf, want die twee door elkaar halen verstemt het
orgel een octaaf. Ze staan nu als twee aparte gegevens in de import.

Beide opschoningen gebeuren bij het inlezen, dus ze werken overal waar de
naam staat: het orgelscherm, de losse registerschermen, de afstandsbediening
en de crescendotabel.

### Vegen over de registers werkt nu ook met de vinger

Met de muis kon je al over de registerknoppen slepen om er in één beweging een
reeks aan of uit te zetten. Op een aanraakscherm gebeurde er niets: de
afhandeling liet alleen de muis toe. Vinger en pen doen nu mee.

Scrollen blijft werken, want het gebaar wordt per richting verdeeld. Staan de
divisies onder elkaar, dan veeg je zijwaarts over een rij registers en scrol
je op en neer door de lijst. Staan ze naast elkaar, dan veeg je op en neer
door een kolom en scrol je zijwaarts langs de divisies.

Herschikken blijft muis-met-Shift. Een aanraakscherm heeft geen Shift.

### Het notatievenster zegt dat het alfa is

Het notenschrift is nog niet nagelopen: toonhoogte, ritme en maatindeling
kunnen afwijken van wat er gespeeld is. Dat stond nergens. Er staat nu een
merkje op de knop "Noteren" en een balk boven in het notatievenster.

### De knop "Extern" is vervallen

Die opende een mapkeuze en gaf het pad door aan dezelfde route als "JM-Rec
import" — hetzelfde werk, twee knoppen. Hauptwerk- en GrandOrgue-sets komen
binnen via de knop ".organ", die beide bestandssoorten accepteert.

### Nagemeten

De zeven talen zijn nagelopen en niet alleen op de nieuwe teksten:

| controle | uitkomst |
|---|---|
| sleutels per taal | 951, in alle zeven gelijk |
| nieuwe alfa-teksten | in alle zeven, elk echt vertaald |
| vervallen Extern-teksten | overal weg |
| vaste teksten in de schermen | geen |
| lege waarden | geen |

En op het draaiende orgel, met twee Hauptwerk-sets:

| in het bestand | op de knop |
|---|---|
| `PED  Bourdon 16` | Bourdon, 16' |
| `PED  Fluit 4` | Fluit, 4' |
| `GO  Quinte 2 2/3` | Quinte, 2 2/3' |
| `P  Bourdon 16 Fuß` | Bourdon, 16' |

Verificatie in code: drie nieuwe unittests — de aanduiding die weg moet en de
aanduiding die moet blijven staan, de kale voetmaat met breuk en voetwoord,
"Mixtuur 4" dat zijn 4 houdt, en de octaafsprong die de voetmaat verschuift.

Het vegen met de vinger is nagemeten met geïnjecteerde aanraakinvoer, dus
langs dezelfde weg als een echt aanraakscherm. Eén veeg langs de
pedaalkolom zette alle vijf registers aan, de veeg terug zette ze alle vijf
uit, en een enkele tik zette er nog steeds precies één om.

## [0.7.53] - 2026-09-22

### Hauptwerk-sets die "leeg" binnenkwamen laden nu wél

Een deel van de Hauptwerk-sets liet zich niet inladen: JM-Orgue meldde dat het
gelukt was en toonde vervolgens een orgel zonder één register.

**Wat er aan de hand was.** Hauptwerk kan een orgeldefinitie "compacted"
wegschrijven. Elk object wordt dan één regel met letter-afkortingen in plaats
van volledige veldnamen:

```
lang:    <Stop><StopID>1</StopID><Name>Gedekt 8</Name><DivisionID>5</DivisionID>…</Stop>
compact: <o><a>1</a><b>Gedekt 8</b><c>5</c></o>
```

De importer kende alleen de lange vorm; die is destijds gebouwd op twee sets
die toevallig níet gecomprimeerd zijn. Alleen het kopblok blijft in beide
vormen leesbaar, en daarom kwamen de naam van het orgel en de bouwer wél door:
precies genoeg om te denken dat het gelukt was.

**Hoe het nu werkt.** De letters volgen de veldvolgorde van het
Hauptwerk-schema, maar die volgorde verschilt per formaatversie: in versie 4
staat bij een zwelkast de pijp voorop, in versie 5 de kast, en `Sample` heeft
in versie 5 meer velden dan in versie 4. Een vaste vertaaltabel zou dus
stilletjes de verkeerde velden pakken. In plaats daarvan leidt JM-Orgue de
betekenis af uit het bestand zelf: welke letter van een pijp bevat uitsluitend
getallen die ook als rangnummer voorkomen, welk veld bevat een bestandsnaam,
welk veld is binnen één rang uniek (dat is de toets). Wat eruit komt is een
gewone veldnamenlijst, zodat de rest van de import — perspectieven,
zwelkasten, release-samples, voetmaten — ongewijzigd werkt.

Vier dingen bleken daarbij verraderlijk, en alle vier zijn ze getest:

- **Een veld dat ontbreekt heeft zijn standaardwaarde, en die is niet altijd
  nul.** Voor de MIDI-noot is het 60, de c' in het midden van het klavier. In
  177 van de 246 rangen van één set ontbrak daardoor precies die ene pijp.
  JM-Orgue leidt die standaard nu af uit de gaten in de rangen.
- **Het aantal toetsen van een register staat er vaak niet.** Eén set noteert
  het bij 8 van de 30 registers; ontbreekt het, dan beslaat het register zijn
  hele rang. Zonder die regel bleef dat orgel helemaal leeg.
- **Een veld op getalbereik kiezen is niet genoeg.** Een veld dat overal `1`
  was viel precies in het bereik van de octaafsprong. Dat kiezen verschuift
  een heel orgel een halve toon — met samples die gewoon bestaan, dus je merkt
  het alleen aan de toonhoogte. Het toetsbereik wordt nu gekozen op wat de
  meeste toetsen een pijp oplevert die in die rang ook echt bestaat.
- **Hetzelfde gold voor de release-grens.** Deze sets hebben drie
  release-opnamen per pijp: één voor een korte tik, één voor een middellange
  en één voor een lange noot. Welk veld die grens is, bleek niet uit het
  bereik — de crossfade-lengte valt er ook in. Het kenmerk is dat releases van
  dezelfde pijp juist in dít veld verschillen, en in de andere velden niet.
  Zonder die regel klonk bij elke toetsduur dezelfde release.

**Stereo-helften van één perspectief horen bij elkaar.** Hauptwerk splitst een
microfoonpositie soms in twee rangen: "(front-L component)" en "(front-R
component)". Die krijgen nu hetzelfde perspectief-label — anders klinken
front-links, front-rechts én rear alle drie tegelijk in plaats van dat je
kiest.

### Twee imports die stil mislukten geven nu een melding

- **Een orgeldefinitie zonder registers wordt geweigerd.** Dat was de tweede
  helft van het probleem: zonder melding is er niets om op te zoeken.
- **Een set met Hauptwerks eigen `.hbw`-opnamen wordt geweigerd.** Hauptwerk
  bewaart zijn eigen meegeleverde set in een gesloten formaat dat alleen
  Hauptwerk zelf kan afspelen. De orgeldefinitie is gewoon leesbaar, dus
  zonder deze controle kwam er een volledig orgel binnen waar geen noot uit
  kwam — 4.501 van de 4.649 opnamen weigerden open te gaan, alleen zichtbaar
  als een regel per opname in het log. De melding noemt nu het formaat en de
  aantallen.

### Nagemeten

Elk sample-pad is op schijf gecontroleerd. Vier sets laadden compleet, met
respectievelijk 16.564, 9.748, 2.316 en 976 opnamen en geen enkele
ontbrekende. De vijfde werd geweigerd omdat zijn opnamen in het gesloten
formaat staan.

En op het draaiende orgel, met een middelgrote set:

- **Klank**: vier registers over drie klavieren, 32 stemmen tegelijk, piek
  0,15.
- **Zwelkast**: open 0,0857 tegen dicht 0,0072, oftewel de ingestelde −20 dB.
  Dat is meteen de test op de omgedraaide velden van versie 5.
- **Koppel**: met alleen een register van het bovenste klavier getrokken
  blijft het hoofdklavier stil, en klinkt het pas mét de koppel ertussen.
- **Release**: na een tik van 100 ms is de staart hoorbaar korter en zachter
  dan na een noot van 2,5 s (piek 0,0116 tegen 0,0235).

Verificatie in code: elf nieuwe unittests — herkenning van het formaat, de
weggelaten c', het toetsbereik zonder expliciet aantal, de omgedraaide
zwelkast, XML-entiteiten, de release-grens (en dat er géén grens uitkomt als
een pijp maar één release heeft), de `.hbw`-weigering, en drie op de
stereo-helften. Plus een diagnosetest die per objecttype toont welke letter
welk veld werd — handig wanneer Hauptwerk ooit weer een veld toevoegt.

### Goed om te weten

Een grote surround-set is zwaar: één perspectief vulde ruim 20 GB
werkgeheugen, en het inladen duurde bijna een uur vanaf een externe schijf.
Twee perspectieven tegelijk past niet in 32 GB.

Nog niet gedaan: de tremulant-opnamen van dit soort sets. Die hangen in
Hauptwerk aan een "alternatieve rang" die bij het aanzetten van de tremulant
wordt ingeschakeld, en die route leest JM-Orgue nog niet.

## [0.7.52] - 2026-09-22

### Nazorg levende wind: wat de review vond

Na 0.7.51 is de hele wijziging door een reviewronde gehaald (vier invalshoeken, elke bevinding door een tegenspreker bestreden): 35 bevindingen, 21 overeind, 14 weerlegd. De zeven die er echt toe doen zijn gerepareerd, plus een handvol kleine.

- **Orgelwissel liet het windmodel van het vórige orgel aanstaan.** De audiothread reset bij een nieuw orgel de zwelkasten en tremulanten, maar niet de wind: laadde je na een orgel met wind een orgel zonder opgeslagen windinstelling, dan ademde en stootte dat met de instellingen van het vorige — terwijl het scherm "uit" toonde. Bestond in mindere mate al sinds 0.7.36; nu worden balgen, laden, stoten, meters en de groepsindeling bij elke orgelwissel schoongeveegd, en pas daarna de opgeslagen groepen van het nieuwe orgel gezet.
- **Galmstaarten bogen nog mee met de loslaatopstoot.** 0.7.51 bouwde de windgevoeligheid van een staart in 200 ms af, maar liet hem intussen de druk volgen — precies in het venster waarin de opstoot komt: een pleno loslaten gaf alle staarten een korte "whoop" omhoog. Nu bevriest een losgelaten pijp (en zijn staart) de afwijking van het moment van loslaten: wat nog klinkt is uitsterven en opgenomen galm, en dat volgt de wind niet meer. Eenvoudiger én fysisch juist; de afbouw over 200 ms is weg.
- **Mixturen zonder voetmaat wogen als een 8'-register.** GrandOrgue-sets zonder HarmonicNumber geven "8'" terug, en de familiefactor 1,5 maakte een Mixtuur IV daarmee ruim vier keer te zwaar in het windverbruik (en te traag als resonator). Een mixtuur rekent nu op zijn hoogste koorpijp (2' op een manuaal, 4' op het pedaal) en weegt zoveel vloerpijpjes als hij koren heeft, uit de naam ("IV", "4-5f.", anders 4): een Mixtuur IV op c' trekt 0,12, een 8'-prestant op dezelfde toets 0,35.
- **De schuif "Maximale winddaling" was boven 10 % dood.** Een vaste klem in de mengloop hield de afwijking die de pijpen zien op −10 %, terwijl balg en meter wél dieper gingen: schuif op 20 %, meter op 80 %, klank op 8 cent. De klem volgt nu de ingestelde daling (bij 5 % blijft alles zoals gemeten). En de hint eronder rekende met de volle daling, terwijl "vol werk" per definitie de hélft is: hij toonde 2× te veel cent. Nu "bij een vol werk zakt een prestant zo'n 2 cent, een fluit of mixtuur 4 cent, 0,4 dB zachter" bij 5 %.
- **De voorkeuze "Hollands" zette per ongeluk de grote balg.** Balggrootte bepaalt sinds 0.7.51 ook hoeveel vol werk de balg aankan; de knop "Ook op de schuiven" zette Hollands op 100 % en maakte het pleno daarmee statisch vlakker dan Neutraal. Omgedraaid, zoals het hoort: spaanbalgen zijn de kleine, nerveuze balg (50 %, daling 6 %), de magazijnbalg met ventilator de grote, rustige (100 %, daling 3 %).
- **De pedaalreferentie stond op de verkeerde toetsen.** "Vol werk" voor het pedaal werd op c–c' gerekend terwijl het pedaal in C–c wordt bespeeld: één Subbas-C op een eigen pedaalbalg zakte al bijna maximaal. Nu twee noten in het groot octaaf.
- **Doffer was 2,5× te zwak** tegenover de Hauptwerk-referentie uit het plan (−2 dB op de hoge boventonen bij 3 % minder wind): bij het gemeten pleno gaf hij −0,4 dB, onder de hoordrempel. Nu −1 dB bij het pleno, −2,4 dB bij een diepe schrik.
- **Verschil per pijp en "tongwerken apart" werken nu meteen** op klinkende pijpen, niet pas bij de volgende aanslag.
- **Live de daling verlagen** terwijl de balg ingezakt was gaf een sprong (de ondergrens verschoof in één sample); die kruipt nu.
- **Meetscript** zet na afloop de eigen windgroep-indeling en windinstellingen van het orgel terug (`GET /settings/wind_group`, `POST /settings/wind_restore`), ook als het halverwege strandt — 0.7.51's versie liet het orgel op "elke divisie een eigen balg" en zonder wind achter.
- Correctie op de 0.7.51-notities: het waren elf nieuwe unittests, niet drieëntwintig. Nu vier erbij, waaronder één op de mengloop zelf (een staart houdt de toonhoogte van het moment van loslaten) en één op de koren-uit-de-naam.

Bewust nog niet gedaan (staat in het plan): bij een doorlopend klavier krijgt een toets buiten het bereik het windprofiel van de toets in plaats van de klinkende pijp (een octaaf verschil, alleen als die stand aanstaat); de stemmenmeter telt stemmen en niet pijpen bij meerdere perspectieven.

## [0.7.51] - 2026-09-22

### Levende wind: het Hollandse windmodel

Na 0.7.50 luidde de klacht: "ik mis nog iets waardoor je dat Hollandse levendige effect krijgt." Vier onderzoekslenzen (orgelbouw en akoestiek, wat andere orgelsoftware doet en wat samplesets meegeven, onze eigen code, en de luisteraar), drie onafhankelijke ontwerpen, een jury van drie en een volledigheidscriticus kwamen op hetzelfde uit — en dat is nu gebouwd. Het plan met de goudwaarden staat in `PLAN_windmodel_levend.md`.

**Waar het in zat.** Levende wind is niet dat het hele orgel meezakt (dat deed 0.7.50, en het oor hoort dat als een pitch-bend). Het is dat pijpen op dezelfde wind elkaar iets aandoen:

- **Niet elke pijp zakt evenveel.** Gemeten aan echte pijpen: fluiten en kleine pijpen 1,5-1,8 cent per procent druk, een prestant 1, strijkers 0,6, en tongwerken blijven staan — de tong bepaalt hun toonhoogte, ze worden alleen zachter en dunner. Een pleno met Trompet gaat bij een dip dus even *uit elkaar* en trekt weer strak. Elke stem heeft nu zijn eigen gevoeligheid uit familie (uit de registernaam), grootte (kleine pijpen meer) en een vaste kleine spreiding per pijp. Tot nu toe kreeg alles exact dezelfde 120 cent per eenheid; de referentie (een 8'-prestant rond c') staat nu op 80, omdat het karakter uit de verschillen komt en niet uit de diepte.
- **Niet elke pijp trekt evenveel wind.** Uit de Hauptwerk-orgeldefinities: een 16'-C trekt vier keer een 8'-C en ruim honderd keer een 2'-pijpje. Tot nu toe telde elke stem als 1 — een pedaal-Subbas deed evenveel als een mixtuurpijpje. Nu weegt elke pijp naar voetmaat, toonhoogte en familie, en groeit de inzakking kwadratisch met het verbruik: één register doet niets, het pleno ademt. De referentie voor "vol werk" komt van het orgel zelf (het pleno van de groep), zodat een kistorgel en een domorgel bij hún pleno even ver zakken.
- **Twee tijdschalen.** Naast de trage balg (2-8 Hz) is er nu per divisie een snelle lade (9-15 Hz, instelbaar als "Kanaal": kort en wijd → lang en smal). Die krijgt bij elke inzet een stoot — alleen bij een écht geopend ventiel, niet als een koppel een al klinkende pijp raakt — en bij elk loslaten een opstoot. Kort, aan een gebeurtenis gebonden, nooit periodiek. Zet je pedaal en manuaal op één balg, dan laat een 16'-pijp het liggende discantakkoord schrikken, zoals op een orgel met gedeelde wind.
- **De pijp als resonator.** Een 16'-C kán een dip van 14 Hz niet volgen, een 2'-pijp wel: elke stem volgt de druk nu met een traagheid van acht perioden. Bas is de oorzaak, discant het slachtoffer.
- **Doffer bij inzakking.** Bij lagere druk vallen de hoge boventonen het eerst weg (Fletcher; Hauptwerk doet hetzelfde). Per divisie een lichte kanteling boven 1,5 kHz die met de druk meeloopt.

**Een bug die het ademen bij loslaten in de weg zat.** Release-staarten (de opgenomen galm na het loslaten) telden als windverbruikers, tot het einde van hun opname. Op een natte set bleef de balg daardoor twee tot zes seconden ná het loslaten ingezakt en veerde nooit terug. Nu trekt alleen een klinkende speelstem wind; gemeten: een halve seconde na het loslaten van een pleno-akkoord staat de balg weer op 100 %. En de staarten zelf buigen niet meer mee met latere druk — galm heeft geen toonhoogte die met een pedaalnoot van later meezakt; alleen tijdens de crossfade met de speelnoot volgen ze nog.

**Wat het model bewust níet doet.** Niets toevoegen wat de opname al bevat. Elke pijp is opgenomen met echte wind, dus aanspraak en eigen wiebel zitten al in de sample; de gemeenschappelijke wiebel van de balg is teruggebracht van 0,15 naar 0,04 van de daling, want alle pijpen tegelijk laten wiebelen klinkt als een tremulant. Geen per-pijp-jitter, geen balgwissel-stootjes, geen regulateur-jagen: alles wat periodiek is of zonder oorzaak komt, ervaart het oor als defect.

**Bediening.** In het blok Windmodel staat per groep nu **Karakter**: *Hollands* (spaanbalgen, lange kanalen), *Neutraal* (magazijnbalg met ventilator: alles half zo diep, kort kanaal) of *Eigen* met vier regelaars — Windstoot, Kanaal, Doffer, Verschil per pijp — en de schakelaar "Tongwerken blijven in toonhoogte staan". De drie bestaande schuiven (balggrootte, demping, maximale daling) houden hun betekenis; de knop "Ook op de schuiven" zet ze op de waarden van het karakter. Onder de balgmeter staat nu per lade een balk met de druk van dit moment en een streepje voor de diepste dip van de laatste halve seconde — een schrik van 50 ms valt anders tussen twee schermverversingen — plus wat dat een prestant en een fluit in cent doet. Opgeslagen orgels van 0.7.50 laden met hun eigen balggrootte, demping en daling en krijgen het Hollandse karakter. De standaard maximale daling voor nieuwe groepen is 5 % (was 10 %). Alles in de zeven talen.

**Gemeten** (testset, test-API, Hollands karakter, standaardschuiven): één 8'-register met een vierklank: lade 99,99 % — het orgel ademt niet op één register. Het pleno van het Schwellwerk (15 registers, vierklank): balg 97,5 %. Een 32'+16'-C in het pedaal onder een liggend 2'-akkoord, pedaal op de balg van het manuaal: de lade van het manuaal dipt 6,0 % binnen 50 ms en staat na een seconde weer op 100,0 %; loslaten geeft een opstoot tot 101,8 %; de meter houdt de dip vast. Neutraal dipt 2,7 % in dezelfde situatie; model uit is exact vlak. Nergens dieper dan 8 % kortstondig of 5 % statisch — de grens waarboven organisten van "shaky wind" spreken.

**Goedkoper dan voorheen.** Pas 1 van de mengloop stapte tot nu toe elke sample 32 balgen en 32 tremulanten, ook voor divisies die niet bestaan; nu alleen de echte divisies en de actieve balgen. Bij een stil orgel zakte die pas van 0,95 % naar 0,44 % van de buffertijd. Per stem kost de wind nu twee vermenigvuldig-optellingen per frame in plaats van een 64-bits vermenigvuldiging met een tabel van een halve megabyte per blok; de telling van het verbruik zit in de bestaande voorbereidingslus (één HashMap-lookup per stem per callback minder).

**Wat nog volgt** (na de luistertest, zie het plan): de cancel per toets van de sleeplade (een toets met 16'+mixtuur zakt, de buurtoets met alleen 2' niet), C/Cis-laden, en het inlezen van de windvoorziening uit Hauptwerk-orgeldefinities (verbruik per pijp, welke laden één balg delen).

Verificatie: 23 nieuwe unittests op balg, lade en pijpprofielen (kalibratie van de stoot, kwadratische inzakking, familie uit de naam, Hauptwerk-verhoudingen, deterministische spreiding, geen naveren bij een kort kanaal, binnen de perken bij de wildste stapeling) en `testscripts/test_windmodel_0751.py` met vijftien metingen aan de echte audiomotor. 204 vpo-app-tests en 31 vpo-audio-tests groen.

## [0.7.50] - 2026-09-21

### Het windmodel doet nu wat het belooft

Drie klachten over het windmodel, alle drie terecht: het was niet duidelijk wat het deed, je hoorde er nauwelijks iets van, en een gewijzigde windgroep bij een klavier kwam niet terug in het overzicht. Alle drie opgelost.

**Je hoort het nu.** De winddaling stuurde de toonhoogte aan met 30 cent per eenheid druk. Bij de standaardinstelling (10 % daling) was dat 3 cent — precies op de grens van wat een mens kan horen, en dus in de praktijk niets. Dat is nu 120 cent per eenheid, oftewel zo'n 12 cent bij een vol werk, en het volume volgt de druk recht evenredig in plaats van via een wortel. Gemeten met de testset, tien registers van het Hauptwerk en een akkoord van zeven tonen (70 klinkende pijpen): de druk zakt naar 91,3 %, goed voor 10,4 cent lager en bijna 1 dB zachter.

**En de balg gedraagt zich als een balg.** Onder de motorkap zat een eerste-orde filter, terwijl de regelaar "Demping" beloofde het naschommelen te regelen — een eerste-orde filter kán niet naschommelen, dus die regelaar deed nooit waar hij voor stond. Er staat nu een echte balg: een massa (het gewicht erop) op een veer (de lucht eronder). Zet je een akkoord neer, dan zakt de wind in en veert daarna terug; slap gedempt schommelt hij hoorbaar na, strak gedempt zakt hij alleen rustig in. Daar bovenop een lichte turbulentie die meeschaalt met de daling, zodat een stil orgel ook echt stil staat.

**Je ziet nu dát het werkt.** Onder de aan-uitknop van elke windgroep staat een meter met de winddruk van dit moment, hoeveel pijpen er op die balg staan en hoeveel cent dat scheelt. Speel een akkoord en je ziet de balg zakken. Dat was de enige manier om de vraag "werkt het eigenlijk wel?" fatsoenlijk te beantwoorden.

**En het is uit te leggen.** Het blok heet nu "Windmodel" en begint met drie regels over wat een windmodel is. De regelaars heten "Balggrootte", "Demping" en "Maximale winddaling", elk met een uitleg als je erop blijft staan, en onder de laatste staat wat de gekozen waarde in de praktijk betekent ("bij een vol werk zo'n 12 cent lager en 0,9 dB zachter"). Windgroepen zonder divisies worden niet meer getoond: die konden toch niets laten horen. Alles in de zeven talen.

**De windgroep bij een klavier komt nu meteen terug in het overzicht.** Zette je Hauptwerk op groep 1, dan bleef het overzicht in de instellingen de oude indeling tonen. Oorzaak: het overzicht riep een functie aan om de groep op te zoeken, en Svelte ververst alleen wat letterlijk in het scherm genoemd staat. Nu is de indeling een afgeleide waarde en volgt het overzicht direct. Dezelfde fout zat in de nieuwe drukmeter — die is meteen op dezelfde manier gebouwd. De keuze wordt bovendien 800 ms na de laatste wijziging weggeschreven, zodat hij niet pas bij het afsluiten op schijf belandt.

Verificatie: zeven nieuwe unittests op het model zelf (inzakking hoorbaar maar niet overdreven, verzadiging, naveren bij lage demping, grenzen bij de meest extreme stand, en geen toonhoogtesprong bij het uitzetten) plus een meetscript dat aan de echte audiomotor negen controles doet met een geladen sampleset. 204 vpo-app-tests en 20 vpo-audio-tests groen.

## [0.7.49] - 2026-09-21

### De mengloop gebruikt nu meerdere rekenkernen

Tot deze versie deed JM-Orgue al zijn rekenwerk voor het geluid op één kern, terwijl een moderne pc er acht of meer heeft. Dat was de echte grens achter de polyfonie: het getal in de instelling kon nog zo hoog staan, één kern kwam niet verder.

Gemeten op een i9-10885H (WASAPI, 48 kHz, 480 frames per callback) met de testset en alle 44 registers getrokken, bij 1.024 gelijktijdig klinkende pijpen:

| Rekenkernen | Belasting van de buffertijd |
|---|---|
| 1 | 188 % — ver over de deadline, hoorbaar haperen |
| 7 | 50 % — ruim binnen de marge |

Dat is **een factor 3,6**. Waar één kern rond de 770 stemmen tegen zijn grens liep, is dat nu ruim het dubbele; de polyfonie-instelling is daarmee eerder bindend dan de rekenkracht.

**Het gaat vanzelf goed.** Bij de eerste start op een pc telt JM-Orgue de fysieke rekenkernen, houdt er één vrij voor het besturingssysteem, de bediening en het laden van samples, en topt af op acht. Op een machine met acht kernen komt daar zeven uit; op een tweekerns laptop één, en dan verandert er niets — wat precies de bedoeling is. Die keuze wordt vastgelegd, zodat hij daarna zichtbaar en te wijzigen is.

**En het is bij te stellen.** In Algemene instellingen → Audio staat nu **"Rekenkernen voor het mengen"**, van 1 (uit, precies het oude gedrag) tot het aantal dat deze pc aankan. Eronder staat hoeveel kernen er gevonden zijn en, tijdens het spelen, welk deel van de rendertijd stemwerk is — dat is het deel dat verdeeld wordt. Met de belastingsmeter ernaast is het effect van een andere keuze meteen te zien.

**Wat er onder de motorkap veranderde.** De stemmen van elk blok worden verdeeld over de audiothread en een vaste pool werkerthreads, elk met een eigen opteltabel; die tabellen worden daarna in vaste volgorde opgeteld. De werkers draaien op dezelfde prioriteit als de audio en zetten zelf denormals uit. Ze wachten eerst spinnend en parkeren daarna, zodat een stil orgel geen kernen laat rondtollen.

> **Eén eerlijke kanttekening.** Met meer dan één kern verandert de volgorde waarin de stemmen bij elkaar worden opgeteld, en drijvende-kommaoptelling is niet associatief. Het geluid verschilt daardoor in de zevende decimaal van dat op één kern — onhoorbaar, maar niet bit-identiek. Bij een gelijk aantal kernen is het resultaat wel reproduceerbaar. Wie bit-gelijkheid met vorige versies wil, zet de instelling op 1.

Verificatie: 204 tests, waaronder vier die met 200 echte stemmen aantonen dat verdeeld mengen hetzelfde geluid geeft (verschil onder een honderdduizendste van het niveau) en vijf voor de pool en de kerntelling. Stresstest: 200 keer de pool herbouwen terwijl 576 stemmen klinken — alle stemmen intact, nul gedropte commando's, en evenveel threads voor als na.

## [0.7.48] - 2026-09-21

### De drie getallen uit de Hauptwerk-tabel

**Polyfonie tot 32.768.** Het plafond stond op 4.096 en gaat naar 32.768, hetzelfde getal dat Hauptwerk Advanced noemt. Maar een plafond is geen belofte, en daarover moet ik eerlijk zijn: wat een pc werkelijk haalt bepaalt de rekentijd, niet dit getal. Gemeten op een i9-10885H (WASAPI, 48 kHz, 480 frames per callback, de testset met alle 44 registers getrokken):

| Klinkende stemmen | Belasting van de buffertijd |
|---|---|
| 129 | 12 % |
| 260 | 23 % |
| 436 | 39 % |
| 576 | 56 % |
| 716 | 74 % |

Elke stem kost dus ongeveer 0,10 % van de buffertijd; op één rekenkern ligt de grens rond de 770 stemmen (bij 80 % belasting, waarboven onderbrekingen dreigen). De belastingsmeter naast de instelling toont dat live. Het echte plafond is de ene rekenkern waarop de mengloop draait — dáár valt winst te halen, niet in het getal.

> *Nagekomen correctie: de eerste versie van deze tabel noemde 0,17 % per stem en een grens rond de 500 stemmen. Die meting liep terwijl de sampleset nog in de achtergrond inlaadde, wat de belasting opdreef. De tabel hierboven is de herhaalde meting op een volledig ingeladen orgel.*

**Uitgangen tot 1.024.** Het plafond van de galm-weging ging van 64 naar 1.024, en — belangrijker — de kanaalnummers zelf waren een byte, dus kanaal 255 was het hoogste dat een klavier kon aanwijzen. Dat zijn nu 16-bits getallen, van de instelling tot aan de audiothread en het opgeslagen instellingenbestand. Een interface met honderden uitgangen is daarmee volledig te routeren.

**Samplerate kiezen, tot 96 kHz.** JM-Orgue nam altijd klakkeloos over wat het apparaat als standaard opgaf. In de audio-instellingen staat nu een keuzelijst; bij Toepassen wordt die samplerate gevraagd. Kan het apparaat hem niet, dan blijft de huidige staan en komt er een regel in het logboek in plaats van een mislukte stream.

Eén waarschuwing daarbij, uit de meting op deze pc: onder **WASAPI in gedeelde modus** legt Windows de samplerate vast op wat er bij Geluid → Eigenschappen → Geavanceerd staat; een andere waarde vragen kán daar niet en wordt netjes geweigerd. Onder **ASIO** komt de rate uit het paneel van de driver. De keuzelijst helpt dus waar de host het toelaat, en de hint eronder zegt waar je het anders instelt. Intern rekent de engine al sinds het begin in 32-bits drijvende komma.

## [0.7.47] - 2026-09-21

### Zeven punten uit de vergelijking met andere orgelsoftware

Na het naast elkaar leggen van wat andere orgelsoftware biedt stond er een lijstje met wat zij hebben en wij niet. Op één na is dat lijstje nu leeg.

**Testsignaal per uitgang.** Wie zes of acht kanalen aansluit, weet daarna nog niet welke stekker in welke kast zit. In Algemene instellingen → Audio staat nu een rij kanaalknoppen: klik er een aan en er komt roze ruis (of een sinus van 440 Hz) uit precies dat kanaal. Nog een keer klikken zet hem uit, en hij gaat vanzelf uit zodra je het scherm verlaat.

**Opnamepositie wisselen zonder herladen.** Een positie uitzetten kon altijd al direct — dat weten we nu ook: de samples blijven staan en de positie wordt stilgezet. Zet je "alle posities in het geheugen houden" aan, dan staan ook de uitgeschakelde posities klaar en is áánzetten net zo ogenblikkelijk. Dat kost geheugen, ruwweg maal het aantal posities, dus het is een bewuste keuze per orgel. Tot nu toe vroeg elke wijziging om een volledige herlaad.

**Kort octaaf.** Historische klaviaturen hebben een onvolledige onderste octaaf: de toets die eruitziet als E klinkt als C, Fis als D en Gis als E, en Cis en Dis ontbreken daar. Per klavier aan te zetten, zodat oude muziek met de linkerhand op de juiste toetsen valt. Werkt pas als het toetsbereik is ingeleerd — zonder laagste toets weet de app niet waar de onderste octaaf begint, en dan doet het vinkje niets in plaats van iets verkeerds.

**Doorlopend klavier.** Toetsen buiten het opgenomen bereik van een register zwijgen niet meer, maar spelen de pijp een octaaf hoger of lager. Een klavier van 61 toetsen speelt daarmee door op een sampleset van 56 tonen, zoals een orgel met een herhalende bovenoctaaf. De toonhoogte klopt op het octaaf, niet op de halve toon — maar er valt geen gat waar niets klinkt.

**Koppels erbij.** Een sampleset die zelf koppels meebrengt onderdrukte tot nu toe de hele afgeleide lijst: had het orgel geen sub- of superoctaafkoppel, dan was die ook niet te krijgen. Onder de koppels staan nu de koppels die de app uit de klavierindeling kan afleiden maar die in de set ontbreken. Aanvinken en ze staan meteen op de koppelbalk, zonder herlaad. De actiecodes van de bestaande koppels blijven ongemoeid, dus ingeleerde MIDI-knoppen verspringen niet.

**System Exclusive als schakelaar.** Speeltafels die hun registers en pistons via SysEx melden (Hauptwerk-protocol, Johannus) kunnen daar nu ook mee schakelen. De MIDI-invoer gooit SysEx niet langer weg — dat deed de driver standaard wel — en het inleren pakt zo'n bericht net zo op als een noot of een CC. In het instellingenbestand staat de inhoud leesbaar als hex, en met de hand in te typen kan ook.

**Control change als bitveld.** Sommige speeltafels stoppen acht schakelaars in één CC-waarde, elk in een eigen bit. Zo'n bit is nu als schakelaar te kiezen; hij vuurt op de overgang van 0 naar 1.

### Verder

**Luisterprofielen voor de EQ.** Drie knoppen die de banden in één klik vullen: neutraal, koptelefoon (de 16' dreunt op een koptelefoon eerder dan in een kerk) en kleine luidsprekers (onder de 60 Hz kunnen die toch niets, en die energie kost alleen vervorming). Bewust geen correcties per koptelefoonmodel: die zouden gemeten moeten zijn, en dat verzinnen we niet.

### Wat bewust niet is gebouwd

De **VST/AU-plug-in** uit Hauptwerk Advanced. Dat is een andere productvorm — JM-Orgue als instrument in een opnameprogramma — en geen ontbrekende knop. Pas overwegen als iemand er echt om vraagt.

## [0.7.46] - 2026-09-21

### Nagalm: niet meer verpest door een preset

De klacht was dat je de klank van een natte sampleset met de galmpresets kunt verpesten. Twee dingen daaraan:

- **Een knop "Terug naar de opname"** in het nagalmblok zet alle kunstmatige galm in één klik af. Een preset die je klank troebel maakt is daarmee geen zoekplaatje meer, ook niet als je hem al bij dit orgel had opgeslagen.
- **Een regel erboven die zegt dát deze set zijn eigen akoestiek meebrengt**, met het aantal pijpen waarvoor dat geldt. Extra galm is dan smaak, geen noodzaak — en dat staat er nu bij in plaats van dat je het moet weten.

Daaronder is de maatstaf veranderd. JM-Orgue besloot tot nu toe aan de **bestandsnaam** of een set nat was: een `.organ` of een Hauptwerk-ODF kreeg geen standaardgalm, al het andere wel. Dat is nu een feit uit de set zelf: **heeft hij release-opnamen?** Een release is de uitklank van de pijp ín de ruimte, dus staat die erin, dan is de akoestiek al opgenomen. Voor de gangbare sets verandert er niets (drie GrandOrgue-sets in de testbibliotheek leveren 280, 295 en 2.392 pijpen met release-opname en starten net als voorheen droog); wat wel verandert is dat een échte droge ODF-set nu de normale standaardgalm krijgt in plaats van niets, en dat het oordeel niet langer aan een bestandsextensie hangt.

### Tremulant: te zien waar hij vandaan komt

Per klavier staat er nu bij of de tremulant **uit de opname** komt of **nagebootst** wordt. Dat was tot nu toe onzichtbaar, en daarmee was "waarom hoor ik de nagebootste?" een raadsel. Het antwoord is bijna altijd dat de sampleset domweg geen tremulant-opnamen bevat: de meeste GrandOrgue-sets zetten `TremulantType=Synth` en leveren alleen droge pijpopnamen. GrandOrgue zelf bootst de tremulant daar ook na. Heeft een set ze wél (Hauptwerk-"tremmed"-lagen, GrandOrgue `IsTremulant=1`, eigen `_trem`-mappen), dan worden die gespeeld en zwijgt de nabootsing — dat werkte al sinds 0.7.39 en is nu ook te zien.

## [0.7.45] - 2026-09-16

### Treden die ruisen: demping op zwelkast, crescendo en inleren

Een meting op het testorgel met `jm-midimon` bracht aan het licht wat de treden daar werkelijk sturen. Alle drie de zweltreden gebruiken CC 7, elk op een eigen kanaal (6, 7 en 8), dus ze zijn prima uit elkaar te houden. Maar het signaal zelf is ruw: in rust wiebelt een trede eindeloos twee eenheden op en neer, en tijdens het trappen zitten er losse uitschieters van 30 tot 70 eenheden tussen. Bewegen er twee treden tegelijk, dan is bijna een derde van de berichten onbruikbaar — de speeltafel leest zijn treden om beurten uit met één meetschakeling en neemt de tijd niet om tussen de kanalen te settelen, zodat de ene trede de waarde van de andere meekrijgt.

JM-Orgue nam die waarden tot nu toe ongefilterd over. Daardoor:

- **trilde de zwelkast mee** met de rustwiebel, en ging er bij elke wiebel een commando naar de audiothread;
- **sprong het generaal crescendo dwars door zijn hysterese heen**: registers die aan- en uitsprongen terwijl de organist rustig trapte;
- **kwam het inleren nooit tot rust.** Een trede die blijft wiebelen "beweegt" volgens de inleerkiezer altijd, dus wachtte elke inleerbeurt de volle vijftien seconden uit om daarna op de terugval uit te komen. En een uitschieter op het verkeerde moment zette de ingeleerde laagste of hoogste stand tientallen eenheden mis.

Elke ingeleerde trede gaat nu door een demping in drie stappen: een mediaan over de laatste vijf waarden (haalt losse uitschieters weg), een snelheidsbegrenzing van één eenheid per milliseconde (een voet haalt de volle pedaalweg in ruim honderd milliseconde, dus echt spel wordt nooit geremd — een sprong van 70 eenheden in 5 ms wel), en een rustband van twee eenheden zodat de wiebel geen commando's meer stuurt. De uiterste standen 0 en 127 komen altijd door, en na een stilte geldt een nieuwe waarde meteen: het afspelen van een midibestand en de test-API blijven exact. Pistons op een CC blijven ongefilterd, zodat de flankdetectie geen korte druk mist.

Op de gemeten reeksen daalt de gemiddelde sprong tussen twee doorgegeven standen van 17 naar 2 eenheden in het ergste geval, en van 9 naar 2 bij een gewone beweging.

### Opgemerkt bij de meting, niet op te lossen in software

Trede 1 van het testorgel levert over zijn volle weg maar 25 van de 127 eenheden (twee metingen, 2..27 en 3..29). Dat wijst op de mechaniek of de potmeter van die trede, niet op de software; met zo weinig bereik blijft een zwelkast grof en komt een crescendo niet boven de onderste trappen uit.

## [0.7.44] - 2026-09-15

### Zweltreden en generaal crescendo: inleren, verdringen en terugveren

Na de test op het testorgel ("zwelpedaal en generaal crescendo werken nog niet naar behoren") is het hele pedaalpad doorgelicht. De gevonden oorzaken en reparaties:

- **Inleren koos "de laatst geziene CC".** Een tweede trede die in rust een beetje ruist, of een speeltafel die bij elke beweging álle tredewaarden opnieuw stuurt, won daardoor van de trede die je bewoog: je leerde de verkeerde trede in, of het inleren duurde 20 s. Nu wint de trede met de grootste slag die tot rust is gekomen; ruis en stilstaande treden tellen niet mee. Een 14-bits fijnregel-CC wordt per kanaal genegeerd.
- **Een verdrongen of gewiste zwelkoppeling liet de kast op de laatste pedaalstand staan** (gedempt, met laagdoorlaatfilter) zonder trede om hem nog open te zetten. Leerde je het crescendo in op een trede die als zwelkast bekend was, dan bleef die divisie zacht: "als het één werkt, werkt het ander niet". De kast gaat nu open zodra haar koppeling verdwijnt.
- **Een audiowissel of herlaad maakte de door de trede getrokken registers "handmatig"**: terugveren nam ze daarna niet meer weg. De trede-registers overleven de herlaad nu als claims van de trede en veren gewoon terug.
- **Crescendo-koppeling wissen** liet de trede-registers staan; hij zet nu eerst trap 0.
- **Na een setzer-oproep of General Cancel** bleef de crescendotrap op N staan terwijl de trede-registers handregistratie waren geworden: de trede terugnemen trok dan de registers van de lagere trap bíj ("trede omlaag, geluid harder"). Het crescendo begint nu opnieuw vanaf de bodem: de trede telt pas weer mee nadat hij helemaal terug (trap 0) is geweest. Geldt ook als de matrix koppels bevat.
- **Handmatig een andere trede invullen** erfde bereik en spiegelbeeld van de vorige; een nieuwe (kanaal, CC) begint op 0..127 zonder spiegel.
- **Spiegelbeeld en bereik van de zwel** zijn meteen hoorbaar, niet pas bij de volgende pedaalbeweging.
- **Dode zone van het crescendo** van 4 naar 8: een trede die in rust een paar eenheden boven de ingeleerde laagste stand blijft hangen hield trap 1 vast.
- **Zwelstand die bij een volle audiowachtrij niet weg kon** verdween stil; hij wordt nu bij de volgende ronde alsnog gestuurd.
- **Zwelvinkje uit** wordt nu ook opgeslagen; de gewiste koppeling kwam bij de volgende load terug.
- **MIDI-diagnose in het log:** elke binnenkomende CC wordt (hooguit vier keer per seconde per trede) gelogd met zijn interpretatie: "zwelkast Nevenwerk 50 %", "generaal crescendo" of "geen zwel-/crescendokoppeling". Zo laat het logbestand van het testorgel zien wat elke trede doet.
- **Nog vier bevestigingsvragen** (sampleset knippen, loops aanmaken, minder crescendostappen, nieuw token) wachtten niet op het antwoord; nu wel.

### Nieuw: jm-midimon, MIDI-monitor voor de speeltafel

Los consoleprogramma (`jm-midimon.exe`, als bijlage bij de release) dat alle MIDI-ingangen opent, elk bericht ruw toont en logt, en je stap voor stap door "trede 1 open→dicht, trede 2, trede 3, alle drie" leidt. Per stap: welk kanaal en CC-nummer bewoog, bereik, richting, sprongen, ruis, overspraak van andere treden, 14-bits paren en NRPN. Aan het eind een conclusie of JM-Orgue de treden uit elkaar kan houden. Sluit JM-Orgue eerst af (Windows laat één programma per MIDI-poort luisteren).

## [0.7.43] - 2026-09-15

### Geen zelfherstart meer: "stoort en valt terug naar de bibliotheek" opgelost

Op het testorgel viel 0.7.40 tijdens het spelen steeds terug naar de bibliotheek. De oorzaak zat niet in de bibliotheek zelf: de app herstartte zichzélf. Kon de ASIO-driver in het lopende proces niet opnieuw starten (na een wissel naar WASAPI op hetzelfde apparaat, of nadat de stream was stilgevallen en de bewaking hem niet meer aan de praat kreeg), dan deed de audio-wissel sinds 0.7.31 een volledige herstart van het programma. Elke herstart begint op het startscherm, laadt het orgel opnieuw en schakelt daarna weer naar ASIO. De beveiliging tegen een herhaling werd bij elke start gewist, waardoor het zich kon blijven herhalen.

- De app herstart nooit meer uit zichzelf. Kan ASIO in deze sessie niet meer starten, dan blijft de lopende uitgang gewoon spelen (bij een bewuste wissel) of valt het geluid terug op de standaarduitgang (bij een stilgevallen stream). Het orgel blijft op het scherm staan.
- In beide gevallen verschijnt een balk: "De ASIO-driver kan in deze sessie niet opnieuw starten … Herstart JM-Orgue om ASIO te herstellen", met een knop die de herstart uitvoert nadat instellingen en registratie zijn bewaard. Jij beslist wanneer.
- Met een ASIO-voorkeur werd het laatste orgel bij de start twéé keer geladen: eerst op de standaarduitgang en tien seconden later nog eens op de verse ASIO-thread, midden in het spel. De ASIO-wissel start nu zodra het scherm er is en het orgel wordt pas daarna geladen, één keer. Het startscherm meldt intussen "Audio-uitgang (ASIO) wordt gestart…".
- Het bufferadvies ("Zet de buffer op 128") kijkt nu naar de werkelijke framegrootte van de audio-callback, ook wanneer de driver zijn eigen paneelinstelling aanhoudt; wegklikken geldt tien minuten in plaats van de hele sessie.
- Werd een orgel buiten het scherm om geladen (of het scherm herladen terwijl het orgel bleef staan), dan bleef de bibliotheek in beeld met een spelend orgel erachter. De weergave volgt nu het geladen orgel.
- De status (en de test-API) melden voortaan `audio_ready`, `asio_restart_advice`, `backend_reloads` en `render_frames`; het logbestand markeert elke interne herlaad met zijn reden. Zo is een volgend testorgel-log zonder gissen te lezen.
- Geen enkele bevestigingsvraag werkte: de dialoogbibliotheek van Tauri vervangt `window.confirm` door een asynchrone variant, waardoor "Doorgaan?" bij bijwerken, bij **Afsluiten** (computer uitzetten, ook vanaf een extra scherm) en bij het verwijderen van een MIDI-archiefbestand als "ja" gold zonder dat er een vraag verscheen. De vijf vragen wachten nu op het antwoord; Annuleren annuleert.

## [0.7.42] - 2026-09-15

### Oude instellingen netjes overnemen

- Wie in 0.7.38 dezelfde trede als zwelkast én als generaal crescendo had gekoppeld, kreeg die beide koppelingen bij het laden terug, waarna de zwelkast stil dood was. Bij het laden geldt nu dezelfde regel als bij het inleren: de crescendokoppeling wint, de zwelkoppeling op dezelfde trede wordt weggelaten en het logbestand meldt dat.
- Stond de nagebootste tremulant aan op een klavier dat inmiddels echte tremulant-opnamen heeft, dan klonken opname en nabootsing over elkaar. De opgeslagen voorkeur wordt op zo'n klavier niet meer toegepast; het logbestand meldt dat één keer.
- De controletaak in de bouwstraat draait nu ook de tests van de audiobibliotheek en de kern.

## [0.7.41] - 2026-09-15

### Nazorg na twee controlerondes

Dit is de eerste versie die je via "Nu bijwerken" binnenhaalt. Ze bundelt wat twee onafhankelijke controlerondes over 0.7.39 en 0.7.40 aan het licht brachten.

**Klank**
- Boven de geheugenkap gaf een eindigende stem haar samples terug aan het systeem ín het audioblok, bij het loslaten van een akkoord tot enkele milliseconden in één keer. Dat gebeurt nu op de opruimthread.
- De convolutiegalm rekende op elke partitiegrens alles in één blok uit, wat bij zeer kleine buffers hoorbaar tikte zodra je een eigen impulsrespons gebruikte. Het werk is nu gelijkmatig over de blokken verdeeld.
- Het tremulant-commando telde niet mee in het werkbudget van het audioblok en duwde zijn stemmen erin zonder de staartbegrenzing; dat is rechtgezet, net als de boekhouding bij het loslaten van een register.

**MIDI**
- Knoppen die per druk alleen een puls van 127 sturen (voetcontrollers in CC-modus, eigen bouw) vuurden na 0.7.39 nog maar één keer per sessie. Ze werken weer bij elke druk, terwijl pedaalsweeps niet per ongeluk een knop indrukken. Een op waarde 0 ingeleerde knop vuurt bij het indrukken in plaats van bij het loslaten.

**Bijwerken**
- Wie met het msi-bestand installeerde, krijgt voortaan ook een msi-update en niet een tweede installatie ernaast.
- "Controleer op updates" meldt nu eerlijk wanneer de controle mislukt, bijvoorbeeld zonder internet, in plaats van "je gebruikt de nieuwste versie".
- Een vastgelopen download eindigt met een nette melding; twee snelle klikken starten hem niet dubbel.
- De bouwstraat controleert elke handtekening tegen de publieke sleutel voordat een update wordt aangeboden, stopt bij een pre-release, en publiceert niets meer als een bouw wordt geannuleerd.

**Interface en bibliotheek**
- Zeven taalknoppen passen ook op smalle vensters; een bevestigingsvraag toonde letterlijk een plaatshouder; de pagina voor tablet en telefoon meldt de juiste taal en zegt in het Duits "Keine Orgel"; in het Spaans heet het logbestand niet langer "archivo de registro".
- Een orgel op een losgekoppelde schijf wordt niet meer voorgoed als "geen foto" onthouden, ook niet bij Hauptwerk-sets waarvan alleen de pakketten elders staan.
- De bibliotheek wacht bij het openen niet meer op het opfrissen van namen op de achtergrond.

**Bouwstraat**
- Bij elke push draait nu een controletaak met de frontend-build, de vertaalcontrole en alle tests. Tot 0.7.40 draaide er in de bouwstraat geen enkele test.

## [0.7.40] - 2026-09-14

### Bijwerken met één klik, en drie talen erbij

**Bijwerken**
- **Een nieuwe versie installeert zichzelf.** Meldt de app een update, dan haalt de knop "Nu bijwerken" het installatiebestand op, laat de voortgang zien, installeert het en start JM-Orgue opnieuw. De downloadpagina blijft als alternatief bestaan.
- Het pakket wordt ondertekend en de app controleert die handtekening vóór het installeren. Een gedownload bestand dat niet bij de sleutel van JM-Orgue hoort, wordt geweigerd.
- Zoals afgesproken kijkt de app alleen bij het starten en via de knop "Controleer op updates" of er een nieuwe versie is. Er draait geen controle op de achtergrond.
- Let op: het bijwerken werkt vanaf deze versie. Van 0.7.39 naar 0.7.40 gaat nog met de hand, daarna niet meer.

**Talen**
- **Pools, Italiaans en Spaans** erbij. Daarmee spreekt JM-Orgue zeven talen: Nederlands, Engels, Frans, Duits, Pools, Italiaans en Spaans.
- De hele interface is vertaald, inclusief de namen van de 53 stemmingen en de pagina voor tablet of telefoon. Die pagina volgt de taal van het apparaat waarop je hem opent.
- Ontbreekt er ooit een tekst in een taal, dan verschijnt voortaan het Engels in plaats van het Nederlands.

## [0.7.39] - 2026-09-14

### Negen punten van het testorgel: tremulant-opnamen, galm bij korte noten, zweltreden en crescendo, afstandsbediening, startscherm, JM-Rec-namen en orgelfoto's

**Klank**
- **Tremulant met opgenomen samples (GrandOrgue-golfvormtremulant).** Sets die per pijp een aparte tremulant-opname leveren (GrandOrgue `TremulantType=Wave` met `IsTremulant`-attacks en -releases, Hauptwerk-sets met een "tremmed" laag, eigen sets met `_trem`-mappen) krijgen nu een echte tremulantknop: de tremulant-opnamen spelen, inclusief de bijbehorende release, en bij het in- of uitschakelen klinkt een nette overgang op klinkende noten. Voorheen bleef de knop voor zulke sets weg en klonk hooguit de nagebootste tremulant.
- **Galm bij korte noten en het slotakkoord (GrandOrgue-sets).** Drie oorzaken verholpen: de zojuist gestarte nagalm van een losgelaten toets kon door de stemmenbegrenzer meteen weer worden weggehaald (bij een akkoord bleef dan alleen de laatste noot over), korte noten kregen hun nagalm ineens op vol niveau in plaats van vloeiend, en de verkorte releases van toetsduur-varianten werden niet geschaald zoals GrandOrgue dat doet. Staccato gevolgd door een slotakkoord klinkt daardoor weer als in GrandOrgue.

**Zweltreden en generaal crescendo**
- Eén pedaal kan niet langer tegelijk als zwelkast én als generaal crescendo gekoppeld staan. Wie een pedaal opnieuw koppelt, ziet nu welke koppeling daarmee vervalt, en beide vakken worden meteen bijgewerkt. Voorheen kon je twee koppelingen op dezelfde CC maken waarbij er stilletjes maar één werkte.
- Waarschuwing als het crescendopedaal wel gekoppeld is maar het crescendo uit staat of geen trappen heeft.
- **Reactie op pedalen en toetsen tot dertig keer sneller.** De MIDI-lus wachtte per ronde op een Windows-timer die in stappen van ruim vijftien milliseconde tikt, waardoor elke pedaalstand, noot en piston tot 31 ms bleef liggen en een pedaalbeweging in brokjes binnenkwam. De lus wordt nu gewekt door het bericht zelf: gemeten vertraging ging van gemiddeld 29 ms naar ongeveer 1 ms. Dit was de belangrijkste oorzaak van het haperen van zweltrede en crescendo, en het maakt ook het spelen strakker.
- Haperen bij trapwissels: het werk per audio-blok schaalt nu mee met de buffergrootte, zodat een trapwissel met veel registers niet meer in één blok wordt afgehandeld. De statusbalk telt zware blokken en gemiste opdrachten, en bij herhaalde overbelasting met een zeer kleine buffer stelt de app voor de buffer op 128 te zetten.
- Een als knop ingeleerde bediening op een doorlopende regelaar reageert nu alleen op de aanslag. Wie ooit een setzerknop op de CC van een zweltrede leerde, zag bij elke pedaalbeweging registraties omklappen.

**Bediening**
- **Afstandsbediening volgt het orgelscherm.** Tablet of telefoon toont dezelfde indeling als het registreerscherm: dezelfde divisievolgorde, dezelfde registervolgorde, dezelfde knopvorm en alleen de koppels die je zelf zichtbaar hebt gemaakt. Nieuw zijn keuzevinkjes onder Algemene instellingen → Afstandsbediening voor wat er op het externe scherm verschijnt (divisies, koppels, tremulant, setzer, volume, paniekknop). De pagina volgt wijzigingen zonder herladen.

**Starten en bibliotheek**
- Opstartscherm in JM-Orgue-stijl overbrugt de eerste seconden, zodat de bibliotheek en een eventuele updatemelding samen verschijnen in plaats van na elkaar.
- Taalknoppen (NL EN FR DE) op het startscherm.
- Zonder geladen orgel kun je vanuit de instellingen weer terug naar de bibliotheek.
- **JM-Rec-sets heten nu zoals je ze hebt ingevoerd**: kerknaam - orgelbouwer - plaats, in plaats van de afkorting van de projectmap. Bouwer en plaats staan onder de naam op de bibliotheekkaart.
- **Orgelfoto's**: de app zoekt breder (ook de afbeelding uit de GrandOrgue-definitie en de afbeeldingen van een Hauptwerk-pakket) en je kunt op elke bibliotheekkaart zelf een foto kiezen of terugzetten op automatisch.

## [0.7.38] - 2026-09-12

### Gestapelde ranks en perspectieven, hertemperen, afstandsbediening, MIDI-archief, crescendo en zweltreden

**Klank**
- **Gestapelde ranks en microfoonperspectieven.** Registers met meerdere ranks per toets (mixturen/cornetten als aparte ranks in GrandOrgue-ODF's, multi-mic-sets van Hauptwerk, JM-Rec-sets met meerdere microfoonmappen) klinken nu volledig: per toets één stem per rank. Perspectieven (front/rear/dry, of eigen mapnamen) zijn per orgel aan/uit te zetten met eigen volume onder Orgel-Instellingen → Perspectieven; alleen ingeschakelde perspectieven worden geladen (RAM).
- **Hertemperen op gemeten pijptoonhoogte.** Nieuwe standaardstemming "Origineel (zoals opgenomen)": de set klinkt zoals de maker hem afleverde. Kies je een ander temperament, dan wordt — zoals in GrandOrgue en Hauptwerk — per pijp de gemeten afwijking (PitchCorrection, Hauptwerk-pitchvelden, smpl-metadata) verrekend, zodat ook "detuned" geleverde sets zuiver in bijvoorbeeld gelijkzwevend a=440 of middentoon komen te staan. Bestaande opgeslagen stemmingen blijven klinken zoals voorheen (migratie naar "Origineel").

**Generaal crescendo en zweltreden**
- Hysterese op de trapgrenzen: registers klapperen niet meer bij pedaalruis.
- Klikken op een trap in de editor is nu net zo additief als het pedaal: handmatig getrokken registers en echte ODF-koppels blijven staan; terugtreden haalt alleen weg wat het crescendo zelf bijtrok; crescendo uitschakelen ruimt op; een handmatig teruggeduwd register wordt niet meer "geclaimd".
- Lege hogere trappen erven de dichtstbijzijnde gevulde trap; de matrix, aan/uit en het aantal trappen worden per orgel in de backend bewaard (niet meer alleen in het venster).
- Zwelkast: pedaalstand wordt na herladen of audio-wissel teruggezet (geen sprong bij de eerste beweging), het klankfilter wordt bij een orgelwissel gereset (geen doffe divisie meer) en de zwelgain loopt gesmootheerd (geen trapjes of zipper bij treden die in stappen sturen).
- Inleren van treden: annuleren/opnieuw breekt de vorige leerlus af, een te klein bereik wordt geweigerd, het zwelkast-vinkje uitzetten wist de koppeling niet meer; wijzigingen aan bereik/inversie worden bewaard; crescendo-CC werkt nu ook bij het afspelen van MIDI-opnamen.

**Bediening**
- **Afstandsbediening in het netwerk** (Algemene instellingen → Afstandsbediening): schakel in, scan de QR-code of open de link op een tablet of telefoon in hetzelfde netwerk, en bedien registers, koppels, tremulant, setzer en volume zonder MIDI-hardware. Beveiligd met een token; standaard uit. (Windows vraagt bij de eerste keer om firewall-toestemming.)
- **Automatisch MIDI-archief** (Algemene instellingen → Algemeen): alles wat je speelt wordt op de achtergrond als MIDI-bestand bewaard (start bij de eerste noot, stopt na instelbare stilte) in Documenten/JM-Orgue-opnames/MIDI-archief, met een lijst van recente opnamen om af te spelen of te verwijderen. Standaard uit.

**Stabiliteit**
- De app logde altijd ook naar stderr; werd hij gestart door een programma dat die uitvoer niet leest (bijv. een testtool of MCP-server), dan bevroor de hele bediening na ±80 KB log terwijl het geluid doorspeelde. Logging naar stderr gebeurt nu alleen op een echte terminal; het logbestand is leidend.

**Test-API**: `/temperament`, `/tuning`, `/perspectives`, `/ranks`, `/midi/archive/*`, `/midi/player/*`, `/remote/*`, `/crescendo*`, `/swell*`, `/midi/inject?cc=`, `/midi/mapping`.

## [0.7.3] t/m [0.7.37] - 2026-08-07 t/m 2026-09-12

Deze versies zijn niet in dit bestand bijgehouden; de volledige notities staan bij de
GitHub-releases (https://github.com/orgelmaker/JM-Orgue/releases). Hoofdpunten: hoofdbalk
op extra schermen en live notatie (0.7.0–0.7.2), MIDI-uit-terugkoppeling, consoleknoppen,
bibliotheek met sampleset-downloads (0.7.32), galm volgt kanalen en release-crossfade (0.7.33),
echte stereo, instelbare polyfonie, koppelbalk en JM-Rec-import (0.7.36), alle uitgangen van
de geluidskaart bij de klavieren en volledige vertaling NL/EN/FR/DE (0.7.37).

## [0.7.2] - 2026-08-07

### Verbeterd — één "Noteren"-knop met "Openen…" binnen het venster

- 🎼 De aparte "Live noteren"-knop is verdwenen: **"Noteren"** opent nu direct het notatievenster (live-modus). Wil je een bestaand MIDI-bestand inladen? Dat gaat via de knop **"Openen…"** in het venster zelf — het bestand komt binnen als extra take per notenbalk (zodat je bestaande opnames niet kwijtraakt), en vervolgens kun je live verder opnemen bovenop wat er al staat

## [0.7.1] - 2026-08-07

### Opgelost — koppel-toets "ontkoppelt" bij dubbele aanslag

- 🎹 **Zelfde pijp via koppel + direct aangeslagen valt niet meer stil bij loslaten van één bron.** Voorbeeld: Pedaal→Hoofdwerk-koppel actief, Pedaal-C ingedrukt, óók HW-C aangeslagen, HW-C weer los → de HW-pijp bleef eerst kort stil, ondanks dat de pedaal-C nog vasthield. De audio-engine deelt nu één "luchtkolom" per pijp met een tellertje: elke bron (directe klavieraanslag, koppel-route, laterale koppel) telt mee bij aanslag, de release komt pas als alle bronnen hebben losgelaten. Extra winst: geen dubbele amplitude / lichte comb-filter meer wanneer dezelfde pijp via twee routes klinkt

### Nieuw — live noteren met lagen en bewerken

- 🎼 **Nieuwe knop "Live noteren"** naast "Noteren": opent een notatievenster met een verse partituur en een rode opname-knop. Zodra je op Opname klikt en gaat spelen, verschijnen de noten meteen op de bladmuziek (per orgeldivisie een eigen notenbalk, Pedaal in de bassleutel). De maat start bij de eerste toets — geen count-in nodig
- 📚 **Lagen met overdub (meerdere takes per balk)**: elke notenbalk heeft een armed-bolletje; klik → daar wordt opgenomen. Onder elke balk staan de takes met vinkjes; nieuwe opname = nieuwe take. Meerdere zichtbare takes op één balk = overdub (samensmelting op tijd). Nieuwe balken en takes bij te maken met "+ Balk" / "+"
- 🎚️ **Ritme-schuif "los ↔ strak"** (fouttolerantie): schuif tijdens of na de opname; strak = alles op het raster, los = kleine timing-afwijkingen krijgen een fijner sub-raster en blijven zichtbaar
- ✂️ **Bewerken vanuit de toolbar of het toetsenbord**: pijl ←/→ selecteert de vorige/volgende noot; ↑/↓ transponeert een halve toon; Shift+↑/↓ een heel octaaf; Delete verwijdert de selectie. **Undo/redo** (Ctrl+Z / Ctrl+Y) op alle bewerkacties + tempo/toonsoort/tolerantie-wijzigingen

### Bekende beperkingen (bewust in scope gehouden voor deze sessie)

- Selectie is nu cursor-gebaseerd (pijltjestoetsen); klikken direct op een noot in de bladmuziek en muisselectie volgen in een latere versie
- Één stem per notenbalk (meerdere overlappende takes worden ingekort tot de volgende inzet); polyfone stemmen op één balk komen later
- Copy/paste + duurwijziging (kwart ↔ achtste ↔ punt) staan op het groeitraject
- Klik-op-noot om te selecteren, drag-drop, dynamiek en tekstlabels zijn expliciet fase 2+

## [0.7.0] - 2026-08-06

### Nieuw — volledige hoofdbalk op extra schermen

- 🪟 **Extra registerschermen kunnen nu de volledige hoofdbalk tonen**: orgelnaam, de tabbladen Orgel / Orgel-instellingen / Algemene instellingen (die werken écht in het extra venster), de profielwissel speakers↔hoofdtelefoon en audio start/stop. Aan/uit te zetten per scherm met de knop "Balk" in de werkbalk (en het pijltje in de balk zelf om te verbergen); de keuze wordt per scherm en per orgel onthouden. Standaard staat de balk uit — het vertrouwde compacte scherm blijft de start
- 🔁 De extra schermen zijn onder de motorkap nu volwaardige consoles: dezelfde registerweergave als het hoofdscherm (inclusief knop-verslepen en MIDI-inleren via rechtermuisklik), met eigen divisiekeuze en indeling per scherm. Acties die het hele programma aangaan (orgel laden/sluiten, profielwissel, nieuw scherm, afsluiten) lopen netjes via het hoofdvenster
- 🎛️ Wijzigingen in knopgrootte, knopvorm, zwelkast-/koppelzichtbaarheid en registervolgorde volgen nu binnen een seconde in álle vensters (ook het hoofdvenster volgt de extra schermen)

### Nieuw — muziek noteren (bladmuziek uit je eigen spel)

- 🎼 **Nieuwe knop "Noteren"** naast de opnameknoppen: je MIDI-opname wordt omgezet naar notenschrift en getoond in een eigen notatievenster — volledig in de app, geen extern programma nodig. Elke divisie krijgt een eigen notenbalk (Pedaal in de bassleutel), gelijktijdige noten worden akkoorden, rusten en overbindingen worden ingevuld
- 🖨️ Vanuit het notatievenster: **afdrukken** (kies "Microsoft Print to PDF" voor een PDF-bestand) en **opslaan als MusicXML** (te openen in elk notatieprogramma). Tempo, maatsoort, toonsoort, kwantisatieraster en titel zijn achteraf bij te stellen; de weergave volgt direct
- 🎚️ **Vrij instelbare balk-indeling**: per notenbalk vink je aan welke divisies erop komen (bv. Hoofdwerk + Nevenwerk samen op één balk, Pedaal apart), met eigen naam en bassleutel-keuze per balk; balken zijn toe te voegen en te verwijderen
- ℹ️ Eerlijke verwachting: vrij ingespeeld werk kwantiseert het mooist wanneer je in een vast tempo speelde; kies anders een grover raster. Bewerken op nootniveau volgt in een latere versie (onderzocht: een inbouwbare open-source editor à la MuseScore bestaat niet; weergave draait op OpenSheetMusicDisplay, BSD-licentie)

### Bekende beperkingen (bewust geaccepteerd)

- Instellingen-schuiven die tegelijk in twee vensters zichtbaar zijn synchroniseren niet real-time; het extra scherm ververst bij het openen van het tabblad
- Een profielwissel die de audio opnieuw opbouwt sluit en heropent de extra schermen (bestaand gedrag)
- Notatie toont één stem per notenbalk: overlappend spel wordt ingekort tot de volgende inzet

## [0.6.14] - 2026-07-29

### Opgelost — audio-wissel (speakers ↔ hoofdtelefoon) liep vast

- 🔒 **Permanente deadlock gedicht**: de uitgestelde ASIO-wissel en het audio-noodherstel namen de load/wissel-vergrendeling en riepen daarbinnen het orgel-herladen aan, dat dezélfde vergrendeling opnieuw nam — die staat dan voorgoed op slot, waarna elke audio-wissel bleef hangen en de eerstvolgende orgel-load of autosave de hele app bevroor
- 🧊 **UI bevriest niet meer tijdens laden/wisselen**: orgel laden, samples-map laden en het automatische instellingen-opslaan draaien nu op een achtergrond-thread (zoals de audio-wissel zelf al deed) in plaats van op de venster-thread — de voortgangsbalk loopt door en de vensters blijven reageren
- 🔁 **Status-poll kon de wissel doodhouden**: de 100ms-statuspoll nam dezelfde lees-vergrendeling twee keer binnen één expressie; zodra de wissel stond te wachten om te schrijven was dat een blijvende blokkade van de UI-thread — herschreven naar één vergrendeling

### Opgelost — hangers bij de generaal crescendo

- 🎹 **Koppels in crescendotrappen lieten stemmen wees worden**: ging een koppel uit terwijl toetsen ingedrukt waren, dan kregen de gekoppelde stemmen nooit meer een note-off (note-off rekent met de níeuwe koppelstand) — permanente hangers. Koppelwissels (crescendo, presets, koppelknoppen) synchroniseren nu de stemmen: weggevallen routes zwijgen, bijgekomen routes klinken direct mee
- 👻 **Spooktoetsen opgeruimd**: de lijst "ingedrukte toetsen" werd nooit gewist bij panic/all-notes-off, orgelwissel of het stoppen van MIDI-afspelen; één achtergebleven toets wekte bij elke crescendotrap opnieuw stemmen tot leven die nooit meer stopten. Alle panic-/wissel-routes wissen de lijst nu mee
- 🦶 **Pedaal-sweeps overbelastten de MIDI-verwerking niet meer**: bij een snelle crescendobeweging telt per verwerkingsronde alleen de laatste pedaalstand (tussentrappen worden overgeslagen) — voorheen kon de stroom trapwissel-commando's de MIDI-thread seconden blokkeren waardoor binnenkomende note-offs verloren gingen (ook een bron van hangers)
- 🎚️ **Trap-/preset-wissel kon een register laten doorklinken**: de vergelijking "wat is er gewijzigd" keek alleen naar de UI-spiegel; kruiste de crescendotrede het commando, dan miste een weggevallen register zijn release — er wordt nu tegen beide administraties gediffed

### Opgelost — zweltrede en extra schermen

- 💡 **Zwelkast-lampjes lopen weer soepel mee bij meerdere schermen**: elk extra registerscherm bouwde elke 300 ms zijn volledige beeld opnieuw op (de wijzigings-check van het hoofdvenster ontbrak daar) — nu wordt alleen bij échte wijzigingen ververst
- 🔄 **Omgekeerd gemonteerde zweltrede via het oude inleerpad** zette de inversie-vlag niet (lampjes en volume liepen andersom) — gefixt
- 🪟 **Extra schermen kwamen na een herstart niet allemaal terug**: bij het heropenen kregen twee schermen die binnen dezelfde milliseconde openden hetzelfde venster-label, waardoor het tweede stil faalde en ook nog uit de onthouden lijst werd gewist. Elk scherm bewaart zijn positie nu ook bij het sluiten

## [0.6.13] - 2026-07-25

### Nieuw — extra registerschermen worden per orgel onthouden

- 🪟 **Extra schermen (2e, 3e, …) komen terug zoals je ze achterliet**: per orgel wordt onthouden welke schermen open stonden, met per scherm de gekozen divisies én de vensterpositie/-grootte. Bij het (opnieuw) laden van het orgel — ook na een herstart — gaan ze automatisch weer open. Zelf een scherm sluiten haalt het uit het onthouden lijstje; een orgelwissel of het afsluiten van de app deed dat voorheen óók (per ongeluk) — dat is gefixt

### Nieuw — opname- en bedieningsknoppen op de extra schermen

- 🔴 **MP3- en MIDI-opname kunnen nu vanaf elk registerscherm** gestart en gestopt worden (de status loopt op alle schermen synchroon), inclusief "Opname afspelen" na een MIDI-opname. Ook "Nieuw scherm" en "Afsluiten" staan nu op de extra schermen

### Nieuw — ronde registerknoppen

- ⚪ **Keuze tussen rechthoekige en ronde registerknoppen** (klassieke trekregisters): knop "Rond"/"Recht" in de werkbalk van het orgelscherm. De keuze wordt per orgel bewaard en geldt automatisch ook voor de extra schermen

## [0.6.12] - 2026-07-24

### Nieuw — natuurlijke galm bij staccato (onderzoek fase C)

- 🌫️ **Release-galm wordt geschaald naar de nootduur**, zoals GrandOrgue: bij een noot die tijdens de aanslag al wordt losgelaten start de release zachter (20-100%, afhankelijk van hoe ver de pijp "op spraak" was), en bij korte noten wordt de galmstaart actief afgebouwd — in de opname is de kerkgalm dan immers nog niet volledig opgebouwd ("time to full reverb", 100-350 ms afhankelijk van de release-lengte). Staccato op natte sets klinkt daardoor niet meer alsof elke tik de volle kathedraalstaart dumpt; lange noten behouden hun volledige, natuurlijke uitklank

## [0.6.11] - 2026-07-24

### Nieuw — release-fase-uitlijning voor natte samplesets (onderzoek fase B)

- 🎼 **Release-samples starten nu fase-uitgelijnd op het klinkende signaal**, zoals GrandOrgue dat doet. Bij het laden wordt per release-sample een uitlijningstabel gebouwd (16×16 amplitude×helling → startpositie); elke spelende stem onthoudt zijn laatste twee golfvorm-waarden, en bij het loslaten begint de release op de positie die daarop aansluit — in plaats van altijd op het begin. Dit haalt de fase-tik weg die je op sets als de testset bij élke losgelaten toets kon horen, zowel bij losse noten als bij het wegtrekken van registers

## [0.6.10] - 2026-07-24

### Verbeterd — treden inleren nu ook met stap-voor-stap-popup

- 🦶 **Zweltrede en generaal crescendo leren nu net als de klavieren**: popup zegt "zet de trede in de LAAGSTE stand en houd hem stil", wordt groen zodra de stand herkend is (met CC, kanaal en waarde), vraagt dan de hoogste stand en bevestigt. Een omgekeerd gemonteerde trede wordt automatisch herkend (inversie), en time-outs geven een duidelijke melding met "Opnieuw"

### Opgelost — presets sprongen alle kanten op tijdens het spelen

- 🎛️ **Preset-knoppen op noot onthouden nu ook het MIDI-kanaal.** Een piston ingeleerd op "noot 20" vuurde voorheen óók wanneer je toets 20 op een klavier speelde — vandaar het continue preset-wisselen tijdens het spelen. Nieuw ingeleerde preset-knoppen reageren alleen nog op hun eigen kanaal (bestaande koppelingen: één keer opnieuw inleren)

### Nieuw — koppels in de generaal crescendo

- 🔗 **De crescendo-matrix heeft nu ook rijen voor de koppels**: vink per stap aan welke koppels erbij komen. De trede claimt — net als bij registers — geen koppels die je zelf al had ingeschakeld

### Onderzoek — externe samplesets (GrandOrgue-vergelijking)

- 🔬 De GrandOrgue-broncode is bestudeerd om onze afspeelopzet voor natte GO-sets te toetsen; volledig verslag in `ONDERZOEK-EXTERNE-SETS.md`. Kern: GrandOrgue lijnt release-samples in FASE uit op het klinkende signaal (wij starten op de cue → tikken bij loslaten) en schaalt release-galm bij staccato ("time to full reverb" — verklaart de "rare galm"). Voorgestelde fasering staat in het verslag; als eerste stap is de release-budget-fade verzacht naar 250 ms (GrandOrgue-niveau)

## [0.6.9] - 2026-07-24

### Verbeterd — klavier inleren met echte stap-voor-stap-popup

- 🎹 **Nieuw inleerproces voor klavieren**: een popup vraagt "druk de LAAGSTE toets in", wordt groen zodra de toets herkend is (met nootnaam en kanaal), vraagt dan de hoogste toets en bevestigt het geleerde bereik. Time-outs en een tweede toets op een ander kanaal geven een duidelijke foutmelding met "Opnieuw" — het oude proces raadde met een timer en gaf geen terugkoppeling

### Opgelost — zweltrede inleren na een eerdere crescendo-koppeling

- 🦶 **Zwel- en crescendo-inleer zijn nu wederzijds exclusief (laatst ingeleerd wint).** Was een trede eerder als generaal crescendo ingeleerd en leerde je hem daarna als zwelkast, dan bleef de oude crescendo-koppeling de CC "claimen" en deed de zwelkast niets. Bij het inleren van een zwelkast wordt een crescendo-koppeling op dezelfde CC nu gewist, en andersom

### Opgelost — pistons op het klavierkanaal klonken nog als noten

- 🎛️ **Het ingeleerde toetsbereik filtert nu ook**: pistons/setzerknoppen die MIDI-noten sturen op hetzélfde kanaal als een klavier (maar buiten het ingeleerde laagste-hoogste-bereik) klinken niet meer als orgelnoten en zijn gewoon inleerbaar als preset-knop. Leer wel eerst het klavierbereik in (met de nieuwe popup), anders is er geen bereik om op te filteren

### Opgelost — de testset: kraken en vastlopen bij vol werk loslaten

- 🌊 **Release-staarten begrensd tot een budget (160 tegelijk).** Bij het loslaten van vol werk op een natte GO-set startte per pijp × register een extra release-stem (de opgenomen kerkakoestiek): 200+ nieuwe stemmen in één klap, ruim 600 totaal — de mixer verzoop, het kraakte en de afbouw duurde heel lang. Boven het budget maakt de stilste bestaande staart nu versneld plaats; eigen droge sets hebben geen release-samples en vallen zoals voorheen direct terug naar 0

## [0.6.8] - 2026-07-23

### Opgelost — niets ingeleerd = geen respons (treden én pistons)

- 🦶 **Een zwel-/crescendotrede doet nu niets totdat je hem inleert.** Consoles sturen hun treden standaard als CC7/CC11 (volume/expressie) en een oude "gemaks"-fallback liet elke onbekende CC7/11 meteen het mastervolume regelen — met drie treden had je dus drie ongevraagde volumeregelaars die elkaar overschreven, zonder dat er iets was ingeleerd. Die fallback is verwijderd: een trede krijgt pas een functie als jij hem inleert als zwelkast (per klavier) of als generaal crescendo
- 🎹 **Piston-/setzerknoppen die MIDI-noten sturen klinken niet meer als orgelnoten.** Een klavier zonder ingeleerde koppeling accepteerde voorheen "alle kanalen", waardoor knopdrukken van de console als noten doorklonken. Een klavier reageert nu pas op fysieke MIDI zodra het is ingeleerd (in de MIDI-koppelingen-editor kun je desgewenst nog expliciet "alle kanalen" kiezen). Het schermklavier en de computertoetsen werken gewoon zonder inleren; let op: ook MIDI-bestanden afspelen vereist ingeleerde klavieren op het orgel

### Opgelost — haperen/tikken bij veel registers op grote samplesets

- 🚿 **De logstorm per toetsaanslag is gedempt**: elke noot schreef 1 + (aantal klinkende registers) regels naar console én logbestand — bij vol werk op de testset honderden regels per seconde, die de MIDI-verwerking lieten stotteren precies op de drukke momenten. Per-noot-logging staat nu standaard uit (alleen nog op trace-niveau voor diagnose)
- ⚙️ **Achtergrond-sampleladers draaien onder normale prioriteit**: het decoderen van volledige samples (vol werk aanslaan/loslaten op een natte set) verdrong de audio-verwerking van de CPU — een bekende bron van tikken. De audio-thread heeft nu altijd voorrang; samples laden hooguit iets langzamer bij, wat de preload-buffers opvangen

## [0.6.7] - 2026-07-23

Grote onderhoudsronde: 53 van de 63 bevindingen uit de code-audit van 18 juli verwerkt
(zie AUDIT-2026-07-18.md en FIXLOG-0.6.7.md in de repo; 3 deels, 7 bewust gelaten met reden).

### Audio-betrouwbaarheid

- 🎛️ **Geen zware operaties meer in de realtime audio-lus**: eigen galm-IR's worden voortaan buiten de audio-thread gedecodeerd en voorbereid (geen haper meer bij het laden), grote datastructuren worden niet meer gekopieerd of gealloceerd in de callback, en de "geen sample"-melding logt nog maar één keer per pijp
- 🔇 **Een corrupt sample kan de filters niet meer blijvend vergiftigen**: niet-eindige waarden worden nu vóór de zwelkast-/galm-/EQ-keten afgevangen
- 🎧 **Eigen galm-IR's klinken correct**: samplerate wordt geresampled (galm speelde te snel/langzaam af), 32-bit IR's hebben geen omgekeerde polariteit meer, en een leeg IR-bestand kan de app niet meer laten crashen
- 🔉 **Voice-stealing zonder klik**: bij het 512-stemmen-plafond krijgt de stilste stem een korte fade in plaats van een harde knip
- 📻 **Kanaal-routering valt terug op het voorste paar** wanneer de geconfigureerde kanalen niet op het apparaat bestaan (droog signaal verdween geluidloos terwijl de galm doorklonk)
- 🌊 **ODF-looppunten gelden nu ook voor de volledig geladen sample** (loop versprong hoorbaar op het moment dat de achtergrond-load klaar was)

### Stabiliteit en samenspel van threads

- 🧵 Diverse blokkades en races opgelost: recv-timeouts richting de MIDI-thread (app bevroor als je iets deed tijdens een leer-modus), lock-volgordes gelijkgetrokken (deadlock-scenario), instellingen-opslag geserialiseerd met orgel-loads, en de audio-wissel houdt zijn lock niet meer 2 s vast
- 🎹 **Klavier-inleren laat klinkende noten niet meer eeuwig hangen** (NoteOffs worden nu doorgestuurd tijdens het leren)
- 🚨 **Na een audio-noodherstel of de uitgestelde ASIO-start worden alle DSP-instellingen (volume, galm, EQ, routing, pans) weer toegepast** — voorheen speelde het orgel dan op kale defaults
- 💾 **.jm-settings.json naast het orgel wordt nu echt gebruikt**: op een verse pc/AppData worden alle instellingen (inleren, presets, voicing) daaruit geïmporteerd in plaats van stilletjes overschreven

### GrandOrgue-import en eigen orgels

- 🛡️ **Corrupte orgelbestanden kunnen de app niet meer crashen**: caps op ODF-tellers (ReleaseCount e.d. gaven een ~200 GB-allocatie), ADPCM/misvormde WAVs worden netjes geweigerd i.p.v. een paniek, misvormde REF-regels wijzen niet meer stil naar de verkeerde pijp, en leesfouten in samples worden gelogd
- 🔁 **Eigen-orgel-export is round-trip-correct**: pijpen behouden hun echte toets (discant-registers verschoven twee octaven), voetmaten verdubbelen niet meer, en bas/discant-mappen worden weer als één register herkend
- 🎚️ **Octaafkoppel op het eigen klavier klinkt één octaaf** — niet tot acht octaven doorgestapeld

### Bediening

- 🎬 **MIDI-afspelen**: zoeken, pauzeren en snelheid wisselen springen niet meer en veroorzaken geen noten-vloed
- 🎛️ **Setzer**: geheugenniveau-wissel laadt het juiste niveau, presets lekken niet meer tussen niveaus/orgels, setzer-presets komen nu wél in de per-orgel-opslag terecht, en opgespaarde piston-drukken van tijdens een orgel-load worden niet meer in één keer afgespeeld
- 🪟 **Extra registerpanelen** kapen geen MIDI-preset-acties meer van het hoofdvenster en tonen na een orgelwissel geen leeg paneel meer
- 🌬️ Windgroep-keuze wordt niet meer teruggedraaid terwijl je hem instelt; na een uitgang-/profielwissel worden per-orgel DSP-instellingen opnieuw toegepast; het wijzigen van het aantal crescendostappen wist de matrix niet meer
- 🔌 Twee identiek genaamde MIDI-interfaces verbinden nu allebei; een tweede app-instantie wist het log van de draaiende instantie niet meer; de sampleset-trimtool bewaart cue/release-markers en schrijft crashveilig

## [0.6.6] - 2026-07-20

### Opgelost — instellingen lekten door naar het volgende orgel (o.a. zweltreden)

- 🎚️ **Zwel-, MIDI-klavier-, preset- en crescendo-koppelingen worden bij een orgelwissel volledig gewist** en daarna alleen gevuld met wat het níeuwe orgel zelf heeft opgeslagen. Voorheen bleven de koppelingen van het vorige orgel actief — een zweltrede kon dan het verkeerde klavier aansturen ("er gebeurt iets met het geluid") — en werden ze via de autosave zelfs blijvend in het nieuwe orgel weggeschreven. Elk orgel heeft nu strikt zijn eigen koppelingen (eenmalig per orgel inleren; daarna onthouden)
- 🔊 **Mastervolume en galm van het vorige orgel lekken niet meer in een vers orgel**: een orgel zonder eigen instellingen start nu écht op de standaardwaarden (-6 dB; GO/Hauptwerk-imports droog) in plaats van op de stand van het vorige orgel — en die lek-stand wordt dus ook niet meer als "instelling" van het nieuwe orgel opgeslagen
- 🌬️ Ook het aantal windgroepen en de C/Cis-spreiding gaan bij een orgelwissel terug naar de standaard (vielen buiten de bestaande reset)

### Gewijzigd — generaal crescendo respecteert handmatige registratie

- 🦶 **De crescendotrede claimt geen registers meer die je zelf al getrokken had** (GrandOrgue-gedrag): bij het terugveren van de trede verdwijnen alleen de registers die de trede zélf bijtrok — je eigen registratie blijft onaangetast staan

## [0.6.5] - 2026-07-18

### Opgelost — generaal-crescendo maakte het orgel zachter

- 🎚️ **De crescendotrede dempt het volume niet meer.** Stuurt de trede CC 7 of CC 11 (volume/expressie — gebruikelijk bij veel consoles), dan werd dezelfde pedaalbeweging óók door de algemene expressie-fallback verwerkt: registers kwamen erbij, maar het mastervolume ging tegelijk fors omlaag ("registers erbij, geluid zachter"). Een als crescendo ingeleerde pedaal is nu exclusief crescendo — hij doet niets meer met zwelkast- of expressievolume, ook niet tijdens het afspelen van een MIDI-opname
- 🦶 **Crescendostand start altijd op 0 bij het laden van een orgel** (de teller bleef voorheen op de oude trap hangen, waardoor de eerste pedaalbeweging binnen dezelfde trap niets deed)
- 🔁 **Na het (opnieuw) inleren van de crescendotrede wordt het mastervolume expliciet teruggezet**: tijdens het inleren is de koppeling tijdelijk gewist en kan een CC7/11-pedaal het volume nog dempen via de expressie-fallback; omdat die CC daarna exclusief crescendo is, bleef die demping anders blijvend hangen (gevonden bij de code-audit)

### Opgelost — audio-wissel: registerknoppen bleven "uit" staan

- 🎛️ **Na een speakers↔hoofdtelefoon-wissel tonen de registerknoppen weer de echte stand.** De registratie wérd al hersteld (sinds 0.6.3), maar het orgel-overzicht dat de herlaad teruggaf was gemaakt vóór dat herstel — alle knoppen oogden "uit", en de verversing corrigeerde dat niet omdat de herstelde stand identiek was aan die van vóór de wissel. Wie dan een knop aanklikte zette het register juist wéér uit — het "registers vallen uit"-gevoel. De load geeft nu de stand ná het herstel terug

### Nieuw — kanaalkeuze wisselt mee met de uitvoerprofielen

- 🔀 **Uitvoerprofielen (speakers/hoofdtelefoon) slaan nu ook de kanaalkeuze per klavier op.** Zo speel je op dezelfde ASIO-interface met speakers op eigen kanalen én een hoofdtelefoon op een ander kanalenpaar — de routering wisselt met één knop (of MIDI-knop) mee. "Huidige selectie opslaan" legt host, apparaat, buffer én de kanaalkeuze per klavier vast (op klaviernaam; ook bij een ander orgel met dezelfde klaviernamen toegepast)
- 🧷 De profiel-kanalen gelden als tijdelijke override: de per-orgel opgeslagen kanaalroutering blijft onaangetast bewaard en komt terug zodra je geen profiel (of een profiel zonder kanalen) actief hebt. Handmatige kanaal-wijzigingen terwijl een profiel actief is werken direct en blijven binnen dat profiel gelden; sla het profiel opnieuw op om ze blijvend te maken

### Gewijzigd — schone start bij het laden van een orgel

- 🧹 **Koppels starten nu ook uit.** "Laatste registratie herstellen bij openen" (standaard uit) gold al voor de registers, maar de koppels kwamen onvoorwaardelijk terug uit de vorige sessie. Nu vallen registers én koppels onder dezelfde keuze: optie uit = volledig schone start, optie aan = alles komt terug. (Een audio-wissel behoudt de live registratie uiteraard wél — dat is een herlaad van hetzelfde orgel, geen nieuwe start)

## [0.6.4] - 2026-07-14

### Opgelost — klavieren inleren blijft nu bewaard

- 🎹 **Ingeleerde klavieren en MIDI-kanalen zijn na een herstart gewoon terug.** Twee oorzaken gevonden: (1) de backend herstelde de koppelingen wél bij het laden van een orgel, maar de UI ververste de lijst nooit — je zág dus "leeg" en leerde onnodig opnieuw in; (2) geleerde koppelingen werden alleen bij een nette afsluiting opgeslagen (met een tijdslimiet die dat kon afbreken) — nu worden ze direct na het inleren automatisch bewaard, net als de registratie
- 🔌 **MIDI-klavieren activeren zichzelf**: een console die pas ná de app wordt ingeschakeld (of waarvan de eerste verbindingspoging tijdens de USB-handshake mislukt) wordt nu elke 5 seconden opnieuw geprobeerd — handmatig MIDI "aan/uit zetten" is niet meer nodig

### Opgelost — zwelkasten uit de orgeldefinitie werken nu

- 🎚️ **GO-/Hauptwerk-zwelkasten worden herkend**: moderne orgelbestanden zetten de windlade-koppeling op de rank in plaats van op het register, waardoor de zwelkast-detectie (windlade → Enclosure) nooit aansloeg. de testset's Schwellwerk heeft nu gewoon zijn zweltrede in de app, precies zoals de orgeldefinitie voorschrijft

### Verbeterd — klankkwaliteit GO-sets

- 🌊 **Fase-uitgelijnde loops óók in de eerste seconden van elke noot**: de anti-tik-optimalisatie van looppunten draaide alleen op de volledige samples, niet op de preload-buffers waar elke noot zijn eerste ~2 seconden op speelt. Nu overal; en een loop die door de stilte-trim beschadigd raakte wordt herkend i.p.v. stilletjes verschoven
- 🎼 **Vloeiender interpolatie (4-punts Hermite i.p.v. lineair)**: een 48kHz-set op een 44,1kHz-apparaat (en elke tremulant-/temperament-verstemming) klinkt merkbaar schoner op heldere registers — minder aliasing-ruis
- ⚡ **Drie parallelle sample-laders i.p.v. één**: na het loslaten van een vol akkoord op een natte set worden de release-staarten drie keer zo snel bijgeladen
- 🎛️ **Limiter verfijnd** (plafond -0,26 dB, gedoseerde attack van 1,5 ms): één piek trekt niet langer het hele orgel hoorbaar omlaag. Crescendo-meting op de testset: gelijkmatig stijgend van 1 register tot vol werk, geen "wegzakken" meer

### Gewijzigd — standaardinstellingen voor externe samplesets

- 🌫️ **GO-/Hauptwerk-imports starten voortaan zónder toegevoegde galm** (de kerkakoestiek zit al in de opnamen; de standaard 30% "Dorpskerk" er bovenop gaf een troebel dubbel-galm-geluid). Eigen droge samplemappen behouden de vertrouwde standaardgalm; een zelf ingestelde galm blijft altijd bewaard. Alle andere effecten (EQ, windmodel, C/Cis-spreiding, tremulant-LFO) stonden al correct uit

## [0.6.3] - 2026-07-13

### Opgelost — vol werk: geen vervorming en wegzakkend geluid meer

- 🎛️ **Echte master-limiter in plaats van tanh-vervorming.** Bij een vol werk (honderden stemmen tegelijk) kwam de mix-som ver boven het maximum en drukte de oude tanh-verzadiging per kanaal het signaal plat: hoorbare vervorming ("overstuur"), platgeslagen dynamiek ("gedempt" geluid — meer registers erbij deed niets meer) en een instortend stereobeeld (elk kanaal vervormde onafhankelijk). De nieuwe limiter verlaagt bij een piek de tótale gain (attack direct, release ~250 ms): geen vervorming, de onderlinge balans en het stereobeeld blijven intact, en na de piek veert het niveau vanzelf terug. De MP3-opname gebruikt dezelfde limiter, zodat opnames klinken zoals er gespeeld werd
- 🌬️ **Windmodel-demping herijkt** (alleen relevant als het windmodel aanstaat): de oude formule zat al bij ~3 stemmen op de maximale inzakking, waardoor het model als botte volumedemper werkte bij vollere registraties. De inzakking loopt nu vloeiend op met het aantal stemmen en nadert het maximum pas asymptotisch bij een echt vol werk

### Opgelost — geheugengroei tijdens lang spelen (gekraak/bevriezing)

- 🧠 **RAM-plafond op volledig geladen samples (~1,5 GB, oudste eerst weg).** Elke gespeelde pijp + release bleef voorheen voorgoed in het geheugen: uren spelen op een grote GO-set liet het geheugen tot vele gigabytes groeien → paging → gekraak. Een verdrongen sample is altijd veilig (klinkende stemmen houden hun eigen kopie vast) en komt bij een volgende noot gewoon terug via preload + achtergrondlaad
- 🧹 **Grote geheugenopruiming nooit meer op de audio-thread**: bij een orgelwissel na lang spelen werden gigabytes aan samples ín de audio-callback vrijgegeven — de audio stond dan seconden stil, de watchdog sloeg aan en de app kon volledig vastlopen (live gereproduceerd). Oude sample-verzamelingen gaan nu naar een aparte opruim-thread
- ⏱️ **Commandoverwerking per callback begrensd** (max 256): een tutti-burst wordt over enkele callbacks uitgesmeerd (~5 ms, onhoorbaar) in plaats van één callback over zijn realtime-deadline te duwen

### Opgelost — hoofdtelefoon/kanalen-wissel: registratie blijft nu staan

- 🎚️ **Een audio-uitvoer-wissel gooit de getrokken registers niet meer weg.** De verplichte orgel-herlaad na elke wissel (speakers↔hoofdtelefoon, WASAPI↔ASIO) wiste de registratie en herstelde die alleen wanneer de losse "herstel laatste registratie"-optie aanstond. Nu wordt de live registratie (registers + koppels) vlak vóór de wissel vastgelegd en na de herlaad van hetzélfde orgel automatisch teruggezet — onafhankelijk van die optie
- 🔀 **Race gefixt waarbij het noodherstel/de uitgestelde ASIO-wissel het verkéérde orgel kon terugladen**: laadde je zelf net een ander orgel terwijl het herstel liep, dan werd jouw keuze overschreven door het oude orgel-id. Beide herlaadpaden controleren nu eerst of hun orgel-id nog actueel is
- 🔉 **WASAPI→WASAPI-wissels breken de oude stream nu echt af** (begrensd wachten) in plaats van hem zwevend achter te laten — geen kort dubbel geluid of apparaat-contentie meer direct na de wissel

### Opgelost — GrandOrgue-sets: kwaliteit en stabiliteit

- 🎼 **Loop-naad-tikken op veel GO-sets verholpen**: de fase-uitlijning van looppunten draaide alleen in het standaard-WAV-pad; bestanden met een afwijkende fmt-header (o.a. alle sets van een bekende maker) sloegen die optimalisatie over en hielden hoorbare tikken op de loop-naad. De juiste parser wordt nu vooraf gekozen (fmt-probe) en de loop-optimalisatie draait in álle paden
- 🗝️ **Meerkorige registers worden nu op toets-positie gelegd** (RankFirstAccessibleKeyNumber gerespecteerd): gesplicede koren (geleende bas, repeterende kwint) komen op de juiste toetsen terecht, óók als de ranks niet netjes aansluitend in de ODF staan; een misvormde REF-regel schuift niet langer alle volgende pijpen een toets op. Écht gestapelde koren (zelfde toetsbereik dubbel) spelen nog één koor — dat staat nu expliciet met een waarschuwing in het log
- 🔇 **Stille toetsen zijn nu traceerbaar**: een onopgeloste REF-verwijzing (de bekende stille-toetsen-oorzaak) logt voortaan precies welk register en welke pijp geen sample kreeg; een REF-keten met een cyclus crasht de app niet meer (dieptebegrenzer)
- 🧟 **"Zombie"-stemmen verholpen**: bij een volle achtergrondlaad-wachtrij (tutti loslaten op een natte set) werden laadverzoeken stil gedropt en bleef een stem eindeloos zijn 2-seconden-attackfragment loopen. Wachtrij vergroot (64→1024), verzoeken worden per pijp ontdubbeld en een gedropt verzoek blokkeert een nieuwe poging niet meer
- ⚡ **Zelfde bestand niet meer dubbel gedecodeerd**: REF-gedeelde ranks en same-file-releases gebruiken nu een pad-cache in de achtergrondlader (zelfde geheugen-Arc gedeeld) — minder CPU-pieken bij het loslaten van akkoorden en minder RAM
- 🔁 **Orgelwissel-race gedicht**: een achtergrond-load die pas ná een orgelwissel afrondde kon zijn sample onder een hergebruikte pijp-key van het níeuwe orgel registreren (verkeerde pijp/samplerate). Laadresultaten dragen nu een generatie-stempel en verlopen resultaten worden genegeerd
- 🎛️ **Callback-integratie begrensd**: klaargekomen achtergrond-loads worden met maximaal 16 per audio-callback verwerkt zodat een burst de realtime-deadline niet kan overschrijden
- 🎧 **Extensible-float-WAVs klinken niet meer als ruis** in het preload-pad (WAVE_FORMAT_EXTENSIBLE-subformaat wordt nu gelezen); 8-bit-normalisatie gelijkgetrokken tussen de parsers
- 🚿 **Logspam bij GO-sets weg**: de twee waarschuwingen per bestand (duizenden per orgel-load) zijn gedempt; dit kon bovendien beheerd gestarte processen laten bevriezen zodra de stderr-buffer volliep
- ⌨️ **Tutti-bursts bevriezen de app niet meer**: het commandokanaal naar de audio-thread is vergroot (512→4096) — een vol akkoord op veel registers met koppels stuurde meer commando's dan de wachtrij aankon, waardoor UI/MIDI-aanroepen seconden blokkeerden
- 🧪 Test-API overleeft nu een panic in een handler (alleen relevant voor geautomatiseerd testen)

## [0.6.2] - 2026-07-08

### Opgelost — kraken/haperen bij veel registers (vooral GrandOrgue-sets)

Wortel-oorzaak: de audio-mengloop deed **per klinkende pijp, per sample**
opnieuw werk dat in werkelijkheid constant is — vier HashMap-opzoekingen plus
`powf`/`sin`/`cos`. Bij een volle registratie (honderden gelijktijdige voices
op 44,1 kHz) liep dat op tot tientallen miljoenen bewerkingen per seconde op
één kern, waardoor de render-thread de buffer-deadline miste → buffer-underruns
→ hoorbaar gekraak. Gemeten op de testset: 13 registers + een akkoord zaten al op
~50–70% van één kern; ná de fix voegt hetzelfde spel vrijwel niets meer toe
boven de rusttoestand.

- ⚡ **Per-voice constanten worden nu één keer per audio-callback voorgerekend** i.p.v. per sample: divisie-index, gestapelde voicing (gebruiker + ODF-intonatie) en de tremulant-keuze worden gecachet op de voice. Wind- en tremulant-modulatie worden per divisie (max 32) berekend i.p.v. per voice, en de constant-power panning-cos/sin per divisie één keer per callback. Het hete pad bevat zo geen HashMap-opzoekingen of transcendente functies meer per voice per sample. Live bijregelen van voicing/pan/temperament blijft werken (wordt de eerstvolgende callback opgepikt)
- 🧯 **Harde polyfonie-grens (512 voices) met voice-stealing**: het echte audiopad had géén limiet — de voice-lijst kon onbeperkt groeien (blijvende noten, koppels, tutti + release-staarten) en zo de render-thread over de deadline duwen. Zit de lijst vol, dan wordt de zachtste (bij voorkeur al uitklinkende) voice gestolen
- 🔇 **Logging uit de audio-callback gehaald**: de per-noot `debug!`-regels (die strings opmaakten en op een met de MIDI-thread gedeelde bestands-mutex konden blokkeren) zijn weg uit het NoteOn/NoteOff/one-shot-pad
- 🌫️ **Galm wordt overgeslagen bij mix 0**: de FDN/convolutie-galm draaide voorheen elke sample door, óók als de galm helemaal dicht stond — nu wordt dat rekenwerk overgeslagen
- 🧵 **Geen heap-allocaties meer per audio-callback**: de zes config-momentopnamen (divisie-gains/pans/routing/C-Cis/wind-groepen/zwelkast) werden elke callback gekloond. Ze worden nu als read-guard vastgehouden (die config wordt alleen in de commandofase van diezelfde callback geschreven, dus zonder concurrentie). Op ASIO4ALL, dat callbacks zeer frequent aanroept, scheelt dit merkbaar allocatie-jitter op de audio-thread — een directe bron van gekraak
- 🩺 **Audio-watchdog rijdt kortstondige ASIO-glitches uit**: een enkele stream-fout onder piekbelasting (typisch een ASIO4ALL-underrun waarbij de callbacks gewoon doorlopen) brak voorheen meteen de stream af en kon escaleren naar een volledige herstart + orgel-herlaad — een korte hapering werd zo een langere stilte. De watchdog wacht nu ~0,8 s en herbouwt alleen als de callbacks ook echt stoppen; bij een tijdelijke glitch gebeurt er niets

### Diagnose-notitie: de CPU-basislast komt van ASIO4ALL, niet van de app

Gemeten op de console-PC: met een orgel geladen maar zónder te spelen gebruikt de app op **WASAPI ~0–3% van één kern**, maar op **ASIO4ALL ~50% van één kern** — een vaste last die ASIO4ALL zelf veroorzaakt (kernel-streaming-wrapper, zwaarder bij een kleine buffer). Op een 16-kern-machine is dat ~3% van het totaal en de audio-thread zit ruim onder zijn deadline, dus dit is geen crackle-oorzaak op zich, maar het eet wél de marge op. Wie lagere CPU/meer marge wil: een grotere ASIO4ALL-buffer, een echte ASIO-driver van de geluidskaart, of WASAPI (hogere latency).

### Nog niet in deze versie (bekende resterende punten)

- De release-samples van GrandOrgue-sets worden bij de eerste keer spelen per toets gedecodeerd via een trage handmatige WAV-parser (de snelle decoders falen op deze bestanden); dat geeft korte CPU-pieken bij het loslaten tot de cache warm is (op een multi-core-machine door reservekernen opgevangen). Nog te doen: eenmalig decoderen/ontdubbelen of releases vooraf inladen.

## [0.6.1] - 2026-07-07

### Opgelost — de speakers↔hoofdtelefoon-wissel werkt nu echt

Wortel-oorzaak gevonden met probes op de console-PC: **ASIO4ALL kan binnen één
app-sessie maar één keer initialiseren** (elke her-init faalt blijvend met
"No audio output device found"), en het láden van de ASIO-driver claimt de
WASAPI-endpoints exclusief — waardoor de app met zijn eigen draaiende stream
(en de watchdog die hem elke 2 s herbouwde) om het apparaat vocht.

- 🎧 **ASIO-driver wordt één keer geladen en daarna procesbreed hergebruikt**: elke volgende wissel naar ASIO bouwt een nieuwe stream op de al geladen driver — heen en weer wisselen tussen ASIO-speakers en een WASAPI-hoofdtelefoon werkt nu onbeperkt vaak
- 🚪 **Wissels van/naar ASIO breken de oude uitgang éérst volledig af** (met echte wacht op de audio-thread) vóór de nieuwe wordt gebouwd, met een retry-ladder voor het asynchroon vrijgeven van apparaten; kiest de gebruiker expliciet WASAPI op het apparaat dat de idle ASIO-driver bezet houdt, dan wordt de driver vrijgegeven en opnieuw geprobeerd
- 📋 **Apparaatlijsten laden geen drivers meer**: de ASIO-lijst in Instellingen komt nu uit het register (namen-scan) — het openen van de instellingen doodt de lopende WASAPI-stream niet meer (dat was de mysterieuze watchdog-herbouw bij elke start)
- 🗣️ **Eerlijke wisselresultaten**: een wissel meldt nu gestructureerd wat er echt gebeurd is (gelukt / vorige uitgang hersteld / op standaardapparaat teruggevallen, mét Nederlandse uitleg). De stille "fallback-gemeld-als-succes" — geluid op het verkeerde apparaat terwijl de knop hoofdtelefoon toont — is weg
- 🎯 **Strikte apparaatkeuze**: een gevraagd apparaat dat er niet (meer) is geeft nu een duidelijke fout in plaats van stilletjes naar het standaardapparaat te routeren; bij falen wordt de vórige uitgang hersteld (niet zomaar de default)
- 🧊 **De wissel bevriest de app niet meer**: het wisselcommando draait asynchroon buiten de UI-thread
- 🩹 De echte foutoorzaak wordt gemeld i.p.v. een misleidende "Audio stream did not start within 8s" (apparaatresolutie-fouten bereikten de melding nooit)
- 🖱️ De "Activeer"-knop bij uitvoerprofielen is niet langer uitgeschakeld voor het actieve profiel — opnieuw activeren is een legitiem herstelmiddel; het afgeleide actieve profiel overschrijft de opgeslagen keuze niet meer

### Gewijzigd — nagalm-presets

- 🏛️ **Vaste ruimte-presets zonder schuifregelaars**: kies je Kleine Kapel t/m Concertzaal, dan geldt die klank zoals ontworpen — de schuiven zijn verborgen
- 🎚️ **Nieuwe preset "Eigen (per orgel)"**: mét schuiven (RT60, pre-delay, demping, ruimte), en die instelling wordt per orgel vastgelegd. Oude opslag met bijgestelde schuiven wordt automatisch als "Eigen" herkend zodat je klank behouden blijft
- 💾 **Eigen impuls-respons (convolutie-galm) blijft nu bewaard**: het gekozen IR-bestand wordt per orgel opgeslagen en na een herstart, orgelwissel of audio-wissel automatisch herladen (voorheen moest je hem elke keer opnieuw laden)

### Toegevoegd — alle MIDI-koppelingen handmatig te bewerken

- 🛠️ **Nieuw blok "MIDI-koppelingen (handmatig bewerken)"** in Orgel-Instellingen: álle koppelingen (setzer-knoppen, SET/GC/±1/±10/geheugens, tremulanten, EQ- en crescendo-schakelaar, afsluiten, speakers↔hoofdtelefoon, koppels én registers) in één tabel — type (noot/CC/program change), kanaal, nummer en CC-drempel direct aan te passen, per koppeling te verwijderen (✕), en onderaan handmatig toe te voegen met doel-keuzelijst. Inleren blijft daarnaast gewoon werken (max 4 signalen per doel)
- ⌨️ **Toetsenbereik handmatig**: per klavier zijn de laagste/hoogste MIDI-noot nu direct in te typen (naast de bestaande twee-toetsen-inleer)
- 🦶 **Zwelpedaal en crescendopedaal handmatig**: MIDI-kanaal en CC-nummer per divisie/crescendo direct in te vullen (naast "Leer pedaal"); de crescendo-pedaalkoppeling heeft nu ook een wisknop in de UI



### Toegevoegd

- 🎧 **Snelle wissel speakers ↔ hoofdtelefoon**: sla twee uitvoerprofielen op (host + apparaat + buffer, bijv. luidsprekers via ASIO en een hoofdtelefoon via WASAPI) en wissel met één knop in de kopbalk — of via een ingeleerde MIDI-knop

### Opgelost (wissel-robuustheid, n.a.v. "geen geluid op speakers")

- 🔇 **Mislukte wissel kan het geluid niet meer meenemen**: de profielknop wordt alléén omgezet als de wissel écht slaagt, en bij falen keert de app automatisch terug naar het vorige (werkende) profiel met een duidelijke foutmelding; een wissel naar een afwezig apparaat (hoofdtelefoon uit/los) wordt vooraf geweigerd i.p.v. stilletjes naar een ander apparaat te routeren
- 🔒 **ASIO-exclusiviteit bij het wisselen**: gaat de wissel van ASIO naar WASAPI mis doordat ASIO het apparaat nog exclusief vasthoudt, dan wordt de oude stream eerst netjes gesloten en opnieuw geprobeerd (daarna default host als laatste redmiddel)
- 🧭 **De knop toont altijd de échte uitgang**: het actieve profiel wordt afgeleid uit wat er werkelijk speelt (ook na een app-herstart of een handmatige wijziging in Instellingen) — staat het geluid op de hoofdtelefoon, dan zie je dat meteen in de kopbalk
- 🚑 **Audio-noodherstel**: krijgt de interne watchdog de stream vijf keer op rij niet herbouwd (bv. apparaat verdwenen en de vervanger heeft een ander formaat), dan wordt de complete audio-uitvoer automatisch opnieuw opgebouwd en het orgel herladen — geen blijvende stilte meer die alleen een herstart oploste; het noodherstel herhaalt zichzelf zolang nodig en pakt ook een volledig weggevallen audio-uitvoer op
- ✅ **Een wissel telt pas als geslaagd wanneer er écht audio stroomt**: een stream die wel "start" maar nooit audio levert (het beruchte stille ASIO4ALL-gedrag) wordt nu herkend en als fout gemeld, zodat de app op de werkende uitgang blijft in plaats van stil te vallen; ook een herbouwde stream wordt pas als hersteld beschouwd zodra er callbacks binnenkomen
- 🛟 **Voorkeuren overleven storingen**: valt de app tijdelijk terug op de standaard-uitgang (nood-fallback), dan blijft je opgeslagen voorkeur (bv. ASIO) onaangetast; een tijdelijke storing kan je vaste instelling niet meer wissen
- 🧵 Diverse vastloop-scenario's rond het wisselen gedicht (blokkerende afsluitcommando's op een volle wachtrij, zombie-audiothreads na een time-out, en een race tussen het noodherstel en een handmatige wissel)
- 🎹 **MIDI-kanaal handmatig instellen werkt nu écht**: de kanaal-keuzelijst (1-16) stuurde intern het verkeerde kanaalnummer (één te hoog), waardoor het klavier zweeg na een handmatige keuze en een geleerd kanaal als lege keuzelijst verscheen — weergave en techniek zijn nu correct gekoppeld
- 🚪 **"Laatst geopende orgel automatisch laden bij starten" is nu instelbaar** (Algemene Instellingen, standaard aan) — los van de bestaande optie "Laatste registratie herstellen bij openen"
- 🔗 **Koppels koppelen door (transitief)**: is Pedaal→Hoofdwerk actief én Hoofdwerk→Nevenwerk, dan klinkt het pedaal nu ook door op het Nevenwerk; octaafkoppels sommeren netjes over de keten (4' + 16' = unisono) en kringen worden veilig afgekapt. T.A. op de doeldivisie onderdrukt ook meegekoppelde tongwerken
- 🎼 **GrandOrgue-import volgens de officiële semantiek** (nieuw importspec-onderzoek):
  - **Same-file releases**: bij sets waar de kerkakoestiek ná de loop in hetzelfde WAV-bestand zit (cue-marker-model) speelt het loslaten nu écht de opgenomen ruimte af; aparte release-bestanden starten voortaan op hun cue-marker zoals GrandOrgue doet
  - **Inschalingshiërarchie compleet**: AmplitudeLevel/Gain/PitchTuning van álle niveaus (orgel × windkast × stop/rank × pijp) worden nu gesommeerd — voorheen ontbraken het windkast- en rank-niveau
  - **PitchCorrection niet meer onterecht toegepast**: GrandOrgue gebruikt die alleen bij hertemperen — een Voix Céleste zweeft nu zoals opgenomen, niet dubbel
  - **smpl-loops exact**: het loop-einde is inclusief (GrandOrgue-semantiek, was 1 frame te kort), alle loop-records worden gevalideerd en de langste geldige wint; ODF-loops winnen nu van de WAV-loops (was andersom)
  - **Release-fade toonhoogte-afhankelijk** zoals GrandOrgue: lage pijpen ~184 ms, hoge ~6 ms (was vast 42 ms) — bassen sterven natuurlijker uit
  - 8-bit PCM-samples worden nu ook door de preload-loader geaccepteerd

### Eerder toegevoegd (2026-07-04)

- 🎛️ **Vrije EQ per uitgangskanaal** (GrandOrgue-stijl): onbeperkt banden toevoegen, per band type (piek, laag-/hoogdoorlaat, banddoorlaat, lage/hoge shelf), frequentie, gain, bandbreedte (octaven) en doelkanaal ("Alle kanalen" of één specifiek fysiek kanaal). Oude 3-bands instellingen worden automatisch gemigreerd
- ⛪ **Stereo-galm die altijd werkt**: de algoritmische galm is nu echt stereo (gedecorreleerde L/R-staart), ~12 dB krachtiger gekalibreerd, en de engine valt automatisch terug op de algoritmische galm zolang er geen IR-bestand geladen is (voorheen: convolutie zonder IR = helemaal geen galm). Slider-wijzigingen (rt60/demping/mix) wissen de klinkende galmstaart niet meer
- 🩺 **Audio-zelfherstel**: valt het uitvoerapparaat weg of stopt de stream (bv. bluetooth-koptelefoon die verbindt, apparaatwissel), dan herbouwt de audio-watchdog de stream binnen ~2 s automatisch — voorheen bleef de app geluidloos tot een herstart
- ⏱️ **Actuele audio-status + geschatte latentie** zichtbaar in Algemene Instellingen (host, apparaat, samplerate, kanalen, buffer, ≈ms)

### Opgelost

- 📊 **Laad-voortgang bij het openen van een orgel**: de voortgangsbalk bleef altijd op 0% staan, waardoor een grote (koude) GrandOrgue-set eruitzag als een vastgelopen app — de balk loopt nu echt mee met het aantal geladen samples
- 💾 **Instellingen naast Hauptwerk-orgels**: het `.jm-settings.json`-bestand naast het orgel werd bij Hauptwerk-orgels (en `.Organ`-bestanden met hoofdletter) nooit geschreven of teruggelezen (het orgelbestand werd als map behandeld); ook de console-afbeelding werd daardoor niet gevonden
- 🎹 **Registreren tijdens het spelen werkt nu overal direct**: een register bijtrekken laat ingedrukte toetsen meteen meeklinken (ook via actieve koppels en melodie-/baskoppels) en wegtrekken laat pijpen direct zwijgen — nu ook bij setzer-/preset-oproepen en het generaal-crescendo, niet alleen bij losse registerklikken
- 🔇 **Tikken in loops verholpen**: drie oorzaken gefixt — (1) één sample stilte per loop-omloop wanneer het looppunt op het buffereinde lag (alle preload-buffers en fallback-loops), (2) een hoorbare positiesprong op het moment dat de volledige sample de preload-buffer overneemt (aanloop-trim werd niet gecompenseerd), (3) de FFT-resampler-vertraging werd niet gecompenseerd waardoor 44,1 kHz-sets in de tijd verschoven t.o.v. hun looppunten
- ✂️ **Kniptool bewaart looppunten**: stilte wegknippen gooide de smpl-loop-chunk weg en liet looppunten verschuiven; loops worden nu meegeschoven en teruggeschreven
- ⚡ **Minder aanslagvertraging**: resampler-delay-compensatie (44,1 kHz-sets spreken enkele ms eerder aan) en een strakkere aanslag-envelope (~2 ms i.p.v. ~4 ms)
- 🚦 Eén `ReleaseStop`-audiocommando per weggetrokken register i.p.v. een NoteOff per pijp — een preset-wissel die veel registers wegtrekt kan de command-queue niet meer verstoppen

## [0.5.2] - 2026-07-03

### Opgelost

- 🖱️ **Sorteerlijst-verslepen werkt nu echt**: de registersorteerlijst in Instellingen gebruikte nog native browser-drag (verbodsteken in WebView2); nu hetzelfde betrouwbare pointer-mechanisme als de registerknoppen — met de muis overal op de rij, met touch via het ☰-handvat

## [0.5.1] - 2026-07-03

### Opgelost

- 📚 **Dubbele samplesets in de bibliotheek**: verschillende pad-notaties (forward/backslash) leverden dubbele entries op; paden worden nu genormaliseerd en bestaande duplicaten worden bij het starten automatisch samengevoegd (instellingen blijven behouden)

## [0.5.0] - 2026-07-03

### Toegevoegd

- 🖱️ **Registerknoppen verslepen**: herorden registers direct op het orgelscherm met de muis (klikken blijft trekken; ▲▼ en de sorteerlijst blijven bestaan)
- ↕️ **Verticale indeling vult nu echt kolommen**: van boven naar beneden, kolom vol → volgende kolom; horizontaal blijft rijen vullen
- 🦶 **Pedaalregisters** krijgen geen onterecht "(Bas)"-label meer (bereik-heuristiek geldt alleen voor manualen)
- 🎼 **Echte release-samples** (GrandOrgue + Hauptwerk): bij het loslaten van een toets klinkt nu de opgenomen ruimteakoestiek van de sampleset in plaats van een synthetische fade van 42 ms
- 🎚️ **ODF-inschaling**: Gain/AmplitudeLevel/PitchTuning/PitchCorrection uit de sampleset worden nu toegepast (registerbalans en stemming zoals de maker bedoelde) — als aparte laag naast je eigen intonatie
- 🪗 **Hauptwerk-sets openbaar via de bestandskiezer** (`.Organ_Hauptwerk_xml`), inclusief zwelkasten, tremulant-samplelaag en release-samples; versleutelde sets geven een duidelijke melding
- 🔔 **Percussive-registers** (klok/glockenspiel) spelen one-shot en klinken uit bij note-off, zoals GrandOrgue

### Opgelost

- 🐛 **REF-pijpverwijzingen** resolven nu manual-relatief — herstelt stille toetsen (o.a. de 12 laagste van Bureå's Salicional 8')
- 🎹 **Zwelkast-detectie** is structureel (windchest→enclosure) i.p.v. naam-match — zwelkasten verschijnen nu ook als de windchest-naam afwijkt
- 🌊 **ODF-tremulantparameters** (snelheid/diepte) worden als default overgenomen
- 🎵 MIDI-velocity beïnvloedt het volume niet meer (orgelpijpen klinken altijd vol)
- 🔁 De eerste seconden van een noot gebruiken nu de echte looppunten i.p.v. een noodloop over de attack

- 🔊 **ASIO**: uitgestelde ASIO-wissel bij een opgeslagen ASIO-voorkeur (start op WASAPI, automatische wissel ±10 s na de app-start) — voorkomt dat ASIO4ALL stil blijft na een koude start
- 🔊 **ASIO→ASIO-wissel** sluit nu eerst de oude stream voordat de nieuwe wordt geopend (ASIO-drivers zijn single-client)
- 📊 **Audio-callback-watchdog** in het log — meldt wanneer audio-callbacks stoppen (init én periodiek elke 30 s)
- 🎹 **MIDI-opname**: stopknop stopt de capture nu echt — noten tijdens de opslagdialoog belanden niet meer in het .mid-bestand
- 🎚️ **MIDI-volumepedaal (CC7/CC11)** stuurt nu een correct dB-bereik (was: lineaire waarde als dB geïnterpreteerd, waardoor het pedaal feitelijk niets deed)
- 🩹 **Frontend**: crescendo-stap aanklikken past nu echt de registers toe; SetzerBar-MIDI-acties (tremulant/EQ/afsluiten) werken weer; opgeslagen voicings zichtbaar na herladen; knopgrootte/layout van het registervenster springt niet meer terug; versienummer in de statusbalk is dynamisch

## [0.4.0] - 2026-06-24

### Toegevoegd

#### Opname & weergave
- 🔴 **MIDI-opname** (Standard MIDI File) — neem je spel op als `.mid` in `Documenten/JM-Orgue-opnames`; klein, herbruikbaar, transponeerbaar
- ▶️ **Opname afspelen** — één klik en je hoort jezelf terug op hetzelfde orgel
- 🎧 **MP3-opname** van de live audio-uitvoer (320 kbps stereo, lock-vrij vanuit de audio-thread)

#### Per-orgel instellingen-persistentie
- 💾 **Elk orgel onthoudt z'n eigen instellingen** in `.jm-settings.json`: mastervolume, temperament + fijnstemming, reverb (type/mix/ruimte-preset), 3-bands EQ, per-divisie DSP (zwelkast, tremulant-LFO, stereo-pan, wind-groepen) en UI-voorkeuren (koppel- en zwel-zichtbaarheid, layout, knopgrootte). Geen gelekte instellingen meer tussen orgels

#### Sampleset-tools
- ✂️ **Silence-trim** — detecteert en verwijdert aanloopstilte uit WAV/MP3-samples in een sampleset (originelen naar backup-map)
- 🔁 **Loop-tool** — vindt automatisch een sustain-loop per WAV, bakt een equal-power crossfade op de naad en schrijft de loop points naar de `smpl` chunk

#### Instellingen & UI
- 🌍 **Meertalige UI** (NL/EN/FR/DE) door de hele app, realtime wisselbaar via Sfeer & Layout
- 🗂️ **Instellingen gesplitst** — Algemene Instellingen (audio, MIDI, sfeer, taal) gescheiden van Orgel-Instellingen (reverb, EQ, voicing per orgel); drie tabs Orgel · Orgel-Instellingen · Algemene Instellingen (F1/F2/F3)
- 🖱️ **Universele MIDI-learn** — overal via rechtermuisklik (desktop) of 3 sec vasthouden (touchscreen)

#### Realisme & routing
- 🌬️ **Wind-groepen** — 1 tot 8 windvoorzieningen vrij toewijsbaar aan divisies (pedaal apart, twee manualen op één balg, etc.)
- 🎹 **C/Cis-spreiding** — gescheiden C- en Cis-laden realistisch nagebootst, per orgel instelbaar
- 🔈 **Audiokanaal-verdeling per werk** — stuur elk klavier naar eigen fysieke uitgangen (multi-kanaals opstelling)

#### Developer / testen
- 🧪 **Test-API** — start de app met `--test-api` (standaard poort 8765, alleen 127.0.0.1) voor een HTTP-API t.b.v. testen en automatisering
- 🎚️ **Optionele ASIO-buildfeature** — `cargo build --release -p vpo-app --features asio` compileert cpal's ASIO-backend voor lage latency op Windows

### Gewijzigd

- ⚡ **Snellere sampleset-loading** — bestaande (Hauptwerk/GrandOrgue-)sets laden in seconden; 16 GB RAM volstaat voor grote orgels

## [0.3.0] - 2026-05-05

### Toegevoegd

#### Sfeer & Layout
- 🎨 **Vrij instelbaar layout-systeem** — alle kleuren, lettertype, achtergrond per token aanpasbaar via Instellingen
- 🎨 **5 ingebouwde presets** — Basis (Witte orgelbouwer), Klassiek hout (Eiken), Modern minimalistisch, Nacht (Donker), Avond (Warm donker)
- 💾 **Eigen sferen opslaan** — naam geven en als preset bewaren, met live preview
- 🖼️ **Achtergrond textuur** — eigen afbeelding als achtergrond mogelijk
- 📤 **Sfeer exporteren** als JSON

#### Audio & MIDI
- 🎼 **Per-pijp voicing UI** — interactieve sliders voor volume (±12 dB) en stemming (±50 ¢) per pijp, met visuele indicatoren voor aangepaste pijpen
- 💾 **Voicing persistentie** — automatisch opgeslagen in `.jm-settings.json` per orgel, hersteld bij laden
- ▶️ **MIDI file playback** — `.mid` / `.midi` / `.smf` bestanden afspelen door het orgel met play/pause/stop, seek-balk en snelheidsregelaar (0.5×–2×)
- 🎵 **Sample rate display** — actuele rate + ondersteunde rates van het audio-device, met helptekst voor 96 kHz instelling
- 🎵 **52 historische temperamenten** — Lambert (1774), Barnes-Bach (1979) en Vallotti-Young toegevoegd

#### UX
- 📱 **Touchscreen-optimalisatie systematisch** doorgevoerd via design tokens (`--touch-target`) over alle knoppen, sliders, inputs, lijsten, context menus

### Gewijzigd

- 🎨 **Donker / licht thema toggle vervangen** door vrij instelbaar systeem met presets — meer flexibiliteit voor de gebruiker
- 🎨 **Volledige design tokens migratie** — alle hardcoded kleuren in `styles.css` en componenten omgezet naar CSS custom properties zodat sfeer-aanpassingen consistent doorwerken
- 📦 **CSS architectuur** — één centrale token-set in `:root`, geen losse hex-waarden meer in selectors

### Opgelost

- 🐛 Sample rate stond niet meer expliciet in de UI — nu zichtbaar in Instellingen
- 🐛 Sommige kleur-aanpassingen via Instellingen pakten niet overal door — alle componenten gebruiken nu tokens

## [0.2.0] - 2026-03-28

### Toegevoegd

#### Audio Engine
- 🌬️ **Windmodel per divisie** — reservoir, demping, max drukverlies
- 🎵 **Tremulant LFO synthese** als fallback wanneer geen tremulant-samples beschikbaar
- ⛪ **FDN algoritmische galm** met 6 ruimtepresets (Kapel → Gotische Kathedraal)
- 🎚️ **3-band Parametric EQ** (low shelf + mid peak + high shelf)
- 🔇 **Aanpasbare zwelkast** — volume + frequentie-afhankelijk filter
- 🎼 **Per-pijp voicing** — volume (±20dB) + pitch (±100ct) per individuele pijp
- 🎵 **96 kHz HD audio** support
- 📊 **Per-divisie stereo panning** (constant-power) met persistente waardes

#### MIDI
- 🔵 **Bluetooth LE MIDI** — directe BLE GATT verbinding via `btleplug`
- 🔄 **Auto-connect** alle USB MIDI bij opstarten
- 📝 **MIDI file recording** (Standard MIDI File writer)
- 🎚️ **Activity counter** voor BLE messages

#### Registers & Koppels
- 🎛️ **Drag & drop register sortering** per divisie
- ⬆️ **Superoctaaf** (4', +12)
- ⬇️ **Suboctaaf / Octave Grave** (16', -12)
- 🔇 **Tongwerken Af** per divisie
- 🎼 **Melodiekoppel** (alleen hoogste noot)
- 🎚️ **Baskoppel** (alleen laagste noot, naar pedaal)
- 🎚️ **Generaal Crescendo** met live LED-indicator
- 💾 **8 memory levels × 1000 presets** = 8.000 combinaties
- ⏯️ **Held-notes re-trigger** bij stop toggle

#### Stemmingen
- 🎵 **50 historische temperamenten** (was 33)
- ✏️ **Custom temperament editor** met 12 cent-input fields
- 🎯 **Per-noot tuning** in audio engine

#### UI/UX
- 🌙 **Donker / licht thema** toggle (zon/maan icoon)
- 📱 **Touchscreen-optimalisatie** (`@media pointer: coarse`)
- ⌨️ **Keyboard shortcuts** — F1/F2 navigatie, Esc voor orgel-selectie, arrow keys tussen tabs
- ♿ **ARIA accessibility labels** op stops, koppels, tabs
- 📚 **Orgel bibliotheek** met persistente settings
- 💾 **Auto-save** instellingen in orgelmap + AppData
- 📤 **Export / import** settings als JSON
- 🪟 **Apart register-paneel** venster

#### Bestandsformaten
- 📄 **`.organ` file export** — genereer ODF vanuit sample directory
- 🎵 **MP3 sample support** (naast WAV)
- 🔁 **Loop point extraction** uit WAV smpl chunk
- 🔄 **Auto-resample** naar audio device sample rate

### Gewijzigd

- ✏️ Verwijzingen naar externe orgelsoftware uit UI (algemener gemaakt)
- 🎨 Nieuwe orgelbouwer-stijl UI (crème/bladgoud thema)
- 📁 File logging in `%APPDATA%\nl.jm-orgue.app\jm-orgue.log`
- 🔧 Bundle config voor macOS (.dmg) en Linux (.AppImage/.deb) klaar
- 🎯 Sample rate is nu device-gestuurd (geen hardcoded 48000)

### Opgelost

- 🐛 BLE MIDI HRESULT 0x80000013 ("object closed") door subscribe-retry mechanisme
- 🐛 BLE MIDI deadlock tijdens learn — nieuwe `learn_wait_settled` helpers
- 🐛 BLE MIDI berichten kwamen niet binnen → notification stream wordt nu na subscribe geopend
- 🐛 Crescendo CC werd niet verwerkt — `process_crescendo_cc` toegevoegd
- 🐛 Status check zag BLE-verbonden apparaten niet als "verbonden"
- 🐛 Sample upgrade van preload→full had positie-conversie fout
- 🐛 Custom temperament editor sloot niet correct
- 🐛 Pan slider behield value 0 ongeacht localStorage

## [0.1.0] - 2025-09-17

### Toegevoegd

- Initial release: basis sample playback, MIDI input, .organ ODF parsing
- Convolutie reverb met IR loading
- Setzer met MIDI learn (basis 100 presets)
- Sample directory scanner
- Per-divisie zwelkast (alleen volume)
- 33 temperamenten
- Coupler systeem (unison)
