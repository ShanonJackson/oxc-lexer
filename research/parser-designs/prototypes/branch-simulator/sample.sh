#!/bin/bash
# Sample of project files: every 60th small file, then one medium file.
S=${S:?the folder with corpus/x}
find $S/corpus/x -type f \( -name "*.js" -o -name "*.mjs" -o -name "*.cjs" \) -size +1k -size -40k | sort | awk 'NR%60==7'
