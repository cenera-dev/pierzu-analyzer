import json
import sys

with open(sys.argv[1], encoding="utf-8") as file:
    report = json.load(file)

for finding in report["findings"]:
    print("{file}:{line} {severity} {metric} {message}".format(**finding))

summary = report["summary"]
print(
    f"health {summary['score']}/100 in {summary['files']} files, "
    f"suppressed: {summary['suppressed']}, skipped: {report['skipped']}"
)
no_problems = summary["errors"] + summary["warnings"] == 0
everything_parsed = all(finding["metric"] != "unreadable_code" for finding in report["findings"])
complete = summary["files"] > 0 and not report["skipped"] and everything_parsed
sys.exit(0 if no_problems and complete else 1)
