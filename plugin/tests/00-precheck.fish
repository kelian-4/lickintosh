#!/usr/bin/env fish
# Pré-vérifications avant de charger le plugin. Ne modifie rien.
# Usage : fish tests/00-precheck.fish [chemin/vers/plugin.so]

set -l REF_COMMIT a8a2c24c5bdcec8fc0f65eb24b2933488d90851e
set -g fails 0

function ok
    echo "OK    $argv"
end
function fail
    echo "FAIL  $argv"
    set fails (math $fails + 1)
end
function info
    echo "INFO  $argv"
end

# 1. Hyprland tourne et répond
if not command -q hyprctl
    fail "hyprctl introuvable"
    exit 1
end
set -l ver (hyprctl version 2>&1)
if test $status -ne 0
    fail "hyprctl version échoue : $ver[1]"
    exit 1
end
ok "hyprctl répond"

# 2. Commit identique à la référence
set -l running (string match -r -- 'commit ([0-9a-f]{7,40})' (string join \n $ver))
if test (count $running) -ge 2
    if string match -q -- "$running[2]*" $REF_COMMIT
        ok "commit Hyprland = référence ($running[2])"
    else
        fail "commit Hyprland $running[2] différent de la référence $REF_COMMIT"
    end
else
    fail "commit introuvable dans la sortie de hyprctl version"
end

# 3. Chaîne ABI affichée (pour le rapport)
set -l abi (string match -r -- 'Version ABI string: (.+)' (string join \n $ver))
if test (count $abi) -ge 2
    info "ABI : $abi[2]"
end

# 4. Plugin fourni : existence et commit incorporé
if test (count $argv) -ge 1
    set -l so $argv[1]
    if not test -f $so
        fail "plugin introuvable : $so"
    else
        ok "plugin présent : $so"
        if command -q strings
            if strings $so | string match -q -- "*$REF_COMMIT*"
                ok "le plugin référence le commit de référence"
            else
                info "commit de référence non trouvé dans les chaînes du plugin (vérification non concluante, voir test B4)"
            end
        end
    end
end

# 5. Plugins déjà chargés
info "plugins chargés :"
hyprctl plugin list 2>&1 | string replace -r '^' '      '

# 6. Plantages précédents
set -l crashes ~/.cache/hyprland/hyprlandCrashReport*.txt
if test (count $crashes) -gt 0
    info (count $crashes)" rapport(s) de plantage existant(s) dans ~/.cache/hyprland (anciens ?)"
end

echo
if test $fails -eq 0
    echo "Résultat : tout est OK"
    exit 0
else
    echo "Résultat : $fails échec(s)"
    exit 1
end
