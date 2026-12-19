# Profiling guidance

At plugin revision `9ba7407a96047cc68c03b3926f3a21d0f31fae9f`, linux-perf-profile
case 6 covers unreliable frame pointers, alternative unwinders and recording cost.
The control-flow reference explains how to check tail calls in machine code.

Step 6 of production-continuous-profiling attributed a missing leaf caller to an
omitted frame pointer. A tail transfer can produce the same symptom.
Candidate `c0f1eaf4013b75c9be409bb2e31f86f72830c853` requires checking live
return sites first. Its regression cases distinguish the two causes.
The skill evaluation and its evidence are separate from the native checks here.
