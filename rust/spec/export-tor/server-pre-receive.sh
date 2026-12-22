#!/bin/sh
# Beispiel fuer den Server-Hook pre-receive auf dem GitLab der Firma (Vertrag export-tor, Abschnitt 13.8).
# Das Skript ruft nur das Programm auf; die Entscheidung trifft wb-export-tor. git gibt die Zeilen <alt> <neu> <ref>
# auf stdin weiter und nimmt den Push nur mit rc 0 an. Jeder andere rc lehnt den ganzen Push ab (fail closed).
#
# Annahmen dieses Beispiels (die Firma passt sie an):
# - GitLab CE als Server: der Hook liegt je Repo als Server-Hook pre-receive (spaeter global). GitLab setzt
#   GL_REPOSITORY=project-<id>; das Programm findet damit den Eintrag des Repos in der Zuordnung.
# - Das Programm liegt unter /opt/wb-export-tor/wb-export-tor.
# - Je Repo liegt ein Ordner /etc/wb-export-tor/repos/<id> mit optionen.json und pflichten.json; <id> ist die stabile
#   GitLab-Repo-ID. Die zentral versionierte Zuordnung liegt in /etc/wb-export-tor/zuordnung.json.
# - Die getrennte Freigabestelle schreibt je Freigabe eine Datei nach /var/lib/wb-freigabe/freigaben; der Hook fuehrt
#   die verbrauchten Kennungen in /var/lib/wb-export-tor/verbraucht.json. Nutzer koennen keine dieser Dateien schreiben.
# - Der Server nimmt Push-Optionen an (git config receive.advertisePushOptions true); ein Push nennt eine Freigabe mit
#   git push -o wb-freigabe=<kennung> und Jira-Befehle mit -o wb-jira-freigabe=<kennung>.

programm=/opt/wb-export-tor/wb-export-tor
id=${GL_REPOSITORY#project-}
ordner=/etc/wb-export-tor/repos/$id

case "$GL_REPOSITORY" in
    project-*) ;;
    *)
        echo "wb-export-tor: GL_REPOSITORY fehlt oder nennt kein Projekt" >&2
        exit 1
        ;;
esac
if [ ! -d "$ordner" ]; then
    echo "wb-export-tor: keine Einstellungen fuer dieses Repo" >&2
    exit 1
fi

exec timeout 60 "$programm" hook pre-receive \
    --optionen "$ordner/optionen.json" \
    --pflichten "$ordner/pflichten.json" \
    --verbraucht /var/lib/wb-export-tor/verbraucht.json \
    --zuordnung /etc/wb-export-tor/zuordnung.json \
    --freigaben /var/lib/wb-freigabe/freigaben
