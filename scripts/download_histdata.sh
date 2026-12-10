#!/usr/bin/env bash
# Download free forex data from HistData.com (ASCII format)
# Usage: ./scripts/download_histdata.sh [pair] [year] [month]
# Example: ./scripts/download_histdata.sh EURUSD 2023 1
#
# Data format: YYYYMMDD HHMMSS;O;H;L;C;V (1-minute bars, semicolon-delimited)
# Use load_histdata_csv() in Rust to parse this format.
#
# After download, you can aggregate to 15-min bars using the Python helper:
#   python3 scripts/aggregate_bars.py data/EURUSD_2023_01.csv 15 data/EURUSD_2023_01_15m.csv

set -euo pipefail

PAIR="${1:-EURUSD}"
YEAR="${2:-2023}"
MONTH="${3:-1}"

# Pad month to 2 digits
MONTH_PAD=$(printf "%02d" "$MONTH")

OUT_DIR="data"
mkdir -p "$OUT_DIR"

URL="https://www.histdata.com/download-free-forex-historical-data/?/ascii/1-minute-bar-quotes/${PAIR,,}/${YEAR}/${MONTH}"

echo "To download ${PAIR} ${YEAR}-${MONTH_PAD} data:"
echo ""
echo "1. Visit: $URL"
echo "2. Click the download button to get the ZIP file"
echo "3. Extract the CSV file to: ${OUT_DIR}/${PAIR}_${YEAR}_${MONTH_PAD}.csv"
echo ""
echo "HistData requires manual download (no direct curl support)."
echo "Alternative: Use Dukascopy or other free providers."
echo ""
echo "Once downloaded, load with:"
echo '  let data = load_histdata_csv(Path::new("data/EURUSD_2023_01.csv"))?;'
