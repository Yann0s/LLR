#!/usr/bin/env bash
set -euo pipefail

# ============================================================================
# Déploiement distant via SSH vers un serveur Linux ou macOS :
# 1. Demande le nom/IP du serveur et le nom d'utilisateur (et port SSH optionnel)
# 2. Vérifie la connexion SSH et détecte l'OS & le homedir distant
# 3. Empaquette le projet local (sans target/, .git/, bin/, ni gros .gguf)
# 4. Transfère le projet dans $HOME/<nom_du_projet> sur le serveur distant
# 5. Lance automatiquement scripts/vps_Local_setup.sh sur le serveur distant
#
# Utilisation :
#   ./scripts/vps_REMOTE_setup.sh
#   ./scripts/vps_REMOTE_setup.sh <serveur> <utilisateur> [port_ssh]
# ============================================================================

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
LOCAL_PROJECT_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
PROJECT_NAME="$(basename "$LOCAL_PROJECT_DIR")"

echo "============================================================"
echo "🚀 Déploiement SSH de $PROJECT_NAME (Linux / macOS)"
echo "============================================================"

# 1. Saisie interactive (ou via arguments positionnels)
REMOTE_HOST="${1:-}"
REMOTE_USER="${2:-}"
SSH_PORT="${3:-}"

if [ -z "$REMOTE_HOST" ]; then
  read -r -p "Nom du serveur ou adresse IP (ex: 192.168.10.30) : " REMOTE_HOST
fi
if [ -z "$REMOTE_HOST" ]; then
  echo "❌ Erreur : le nom du serveur ne peut pas être vide."
  exit 1
fi

if [ -z "$REMOTE_USER" ]; then
  read -r -p "Nom de l'utilisateur SSH (ex: test, ubuntu, yannos) : " REMOTE_USER
fi
if [ -z "$REMOTE_USER" ]; then
  echo "❌ Erreur : le nom d'utilisateur ne peut pas être vide."
  exit 1
fi

if [ -z "$SSH_PORT" ]; then
  read -r -p "Port SSH [22] : " SSH_PORT
  SSH_PORT="${SSH_PORT:-22}"
fi

# Multiplexage SSH ControlMaster pour éviter de redemander le mot de passe
SSH_CONTROL_PATH="/tmp/ssh-cm-llr-${REMOTE_USER}@${REMOTE_HOST}-${SSH_PORT}-$$"
SSH_OPTS=(
  -p "$SSH_PORT"
  -o ConnectTimeout=10
  -o StrictHostKeyChecking=accept-new
  -o ControlMaster=auto
  -o "ControlPath=$SSH_CONTROL_PATH"
  -o ControlPersist=120
)
SCP_OPTS=(
  -P "$SSH_PORT"
  -o ConnectTimeout=10
  -o StrictHostKeyChecking=accept-new
  -o "ControlPath=$SSH_CONTROL_PATH"
)

TMP_ARCHIVE="/tmp/${PROJECT_NAME}-deploy-$$.tar.gz"
REMOTE_TMP_ARCHIVE="/tmp/${PROJECT_NAME}-deploy-$$.tar.gz"

cleanup() {
  rm -f "$TMP_ARCHIVE"
  ssh -O exit -o "ControlPath=$SSH_CONTROL_PATH" "${REMOTE_USER}@${REMOTE_HOST}" >/dev/null 2>&1 || true
  rm -f "$SSH_CONTROL_PATH"
}
trap cleanup EXIT INT TERM

echo ""
echo "------------------------------------------------------------"
echo "1. Test de connexion SSH vers ${REMOTE_USER}@${REMOTE_HOST}:${SSH_PORT}"
echo "------------------------------------------------------------"
REMOTE_INFO="$(ssh "${SSH_OPTS[@]}" "${REMOTE_USER}@${REMOTE_HOST}" 'printf "%s|%s|%s\n" "$(uname -s)" "$(uname -m)" "$HOME"')"
IFS='|' read -r REMOTE_OS REMOTE_ARCH REMOTE_HOME <<< "$REMOTE_INFO"

if [ -z "$REMOTE_HOME" ]; then
  echo "❌ Impossible de déterminer le répertoire home de ${REMOTE_USER} sur ${REMOTE_HOST}."
  exit 1
fi

REMOTE_PROJECT_DIR="${REMOTE_HOME}/${PROJECT_NAME}"
echo "✅ Connexion établie !"
echo "   • Système distant : ${REMOTE_OS} (${REMOTE_ARCH})"
echo "   • Homedir distant : ${REMOTE_HOME}"
echo "   • Dossier cible   : ${REMOTE_PROJECT_DIR}"

echo ""
echo "------------------------------------------------------------"
echo "2. Empaquetage du projet local"
echo "------------------------------------------------------------"
# COPYFILE_DISABLE=1 évite les fichiers AppleDouble (._*) lors d'un tar depuis macOS vers Linux
(
  cd "$LOCAL_PROJECT_DIR"
  COPYFILE_DISABLE=1 tar \
    --exclude='./target' \
    --exclude='./.git' \
    --exclude='./bin' \
    --exclude='./models/*.gguf' \
    --exclude='./models/*.part' \
    --exclude='./.venv' \
    --exclude='./.venv-*' \
    --exclude='./venv' \
    --exclude='./.DS_Store' \
    --exclude='*/.DS_Store' \
    --exclude='./._*' \
    --exclude='*/._*' \
    -czf "$TMP_ARCHIVE" .
)
echo "✅ Archive créée : $TMP_ARCHIVE ($(du -h "$TMP_ARCHIVE" | cut -f1))"

echo ""
echo "------------------------------------------------------------"
echo "3. Transfert vers ${REMOTE_USER}@${REMOTE_HOST}:${REMOTE_PROJECT_DIR}"
echo "------------------------------------------------------------"
scp "${SCP_OPTS[@]}" "$TMP_ARCHIVE" "${REMOTE_USER}@${REMOTE_HOST}:${REMOTE_TMP_ARCHIVE}"

ssh "${SSH_OPTS[@]}" "${REMOTE_USER}@${REMOTE_HOST}" \
  "mkdir -p '$REMOTE_PROJECT_DIR' && tar -xzf '$REMOTE_TMP_ARCHIVE' -C '$REMOTE_PROJECT_DIR' && rm -f '$REMOTE_TMP_ARCHIVE' && chmod +x '$REMOTE_PROJECT_DIR'/scripts/*.sh"
echo "✅ Projet transféré et extrait dans ${REMOTE_PROJECT_DIR}"

echo ""
echo "------------------------------------------------------------"
echo "4. Exécution du setup sur ${REMOTE_HOST} (scripts/vps_Local_setup.sh)"
echo "------------------------------------------------------------"
ssh -t "${SSH_OPTS[@]}" "${REMOTE_USER}@${REMOTE_HOST}" \
  "bash '$REMOTE_PROJECT_DIR/scripts/vps_Local_setup.sh'"

echo ""
echo "============================================================"
echo "🎉 Déploiement distant terminé sur ${REMOTE_USER}@${REMOTE_HOST} !"
echo "============================================================"
echo "Pour démarrer la pile sur le serveur distant :"
echo "  ssh -p ${SSH_PORT} ${REMOTE_USER}@${REMOTE_HOST} \"cd '${REMOTE_PROJECT_DIR}' && ./scripts/start_all.sh\""
echo ""
echo "Une fois démarré :"
echo "  • Web UI : http://${REMOTE_HOST}:8081/"
echo "  • API    : http://${REMOTE_HOST}:8081/v1/chat/completions"
echo "  • Route  : http://${REMOTE_HOST}:8081/v1/route"
