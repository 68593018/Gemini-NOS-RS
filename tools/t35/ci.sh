#!/bin/bash
set -euo pipefail
branch=$1
sha=$(git rev-parse "$branch")
id=${2:-}
url=https://api.github.com/repos/68593018/Gemini-NOS-RS/actions/runs
for i in {1..50};do
    if [[ -z $id ]];then
        id=$(curl -fsS --retry 2 "$url?branch=$branch&head_sha=$sha&per_page=$i" | python3 -c 'import json,sys;print(next((v["id"] for v in json.load(sys.stdin)["workflow_runs"] if v["event"]=="push"),""))')
    fi
    if [[ -n $id ]];then
        state=$(curl -fsS --retry 2 "$url/$id/jobs?per_page=$((i+30))" | python3 -c 'import sys,json;j=json.load(sys.stdin)["jobs"];print(",".join(str(v["conclusion"] or v["status"]) for v in j))')
        echo "$branch $sha $id $state"
        if [[ $state == success,success ]];then
            curl -fsS --retry 3 "$url/$id/jobs?per_page=$((i+30))" | python3 -c '
import json,sys
branch,sha,id=sys.argv[1:]
jobs=json.load(sys.stdin)["jobs"]
assert sorted(j["name"] for j in jobs)==["verify (ubuntu-24.04)","verify (ubuntu-24.04-arm)"]
assert all(j["head_sha"]==sha and j["conclusion"]=="success" and str(j["run_id"])==id for j in jobs)
print(json.dumps(dict(branch=branch,commit=sha,id=id,jobs=jobs),indent=2))
' "$branch" "$sha" "$id" >"target/t35/$branch.json"
            exit
        fi
        [[ $state != *failure* && $state != *cancelled* ]] || exit 1
    fi
    sleep 30
done
exit 1
