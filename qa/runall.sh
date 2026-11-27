cd "$(dirname "$0")/.."
mkdir -p work; : > work/runall.log
for t in panels features workspace personal interaction known-layout incognito popup-speed profiles-favicons youtube tools group-persistence devtools15 features15 memory-saver15 experience16 features17 features18 features19 features20 features21 features22 setup22 features23 features24 features25; do
  start=$(date +%s)
  timeout 600 node qa/$t.cjs > work/run-$t.log 2>&1
  code=$?
  echo "$t exit=$code $(( $(date +%s)-start ))s" >> work/runall.log
done
echo DONE >> work/runall.log
