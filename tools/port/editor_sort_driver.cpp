// tools/port/editor_sort_proof.py's C++ half: std::sort (the MSVC STL's, built by clang-cl as the game is) over the
// scenario editor's real lists. Input: the Rust half's file (per case four lines: the head, the ids, the names' ranks
// under the real comparators, Rust's order, Rust's comparisons); output: per case the head, std::sort's order as
// indices, and the comparisons it made: their count and an FNV-1a hash of each pair of indices, in order.
// The comparator is the ranks' order, with the unit types' "type 0 is before everything" rule (rank -1) as the game
// has it: EESETSOUnitTypeNameLess answers true for type 0 on the left whatever is on the right.
#include <algorithm>
#include <cstdio>
#include <fstream>
#include <iostream>
#include <sstream>
#include <string>
#include <vector>

static std::vector<long long> Numbers(const std::string& inLine)
{
    std::vector<long long> theNumbers;
    std::istringstream theStream(inLine);
    for (long long v; theStream >> v;) theNumbers.push_back(v);
    return theNumbers;
}

int main(int argc, char** argv)
{
    if (argc != 2) return 2;
    std::ifstream theFile(argv[1]);
    std::string theHead, theIds, theRanks, theRust, theTrace;
    while (std::getline(theFile, theHead) && std::getline(theFile, theIds) && std::getline(theFile, theRanks) &&
           std::getline(theFile, theRust) && std::getline(theFile, theTrace)) {
        const std::vector<long long> r = Numbers(theRanks);
        std::vector<long> theOrder(r.size());
        for (size_t k = 0; k < r.size(); k++) theOrder[k] = (long)k;
        unsigned long long theCount = 0, theHash = 0xcbf29ce484222325ull;
        std::sort(theOrder.begin(), theOrder.end(), [&](const long& a, const long& b) {
            theCount++;
            theHash = (theHash ^ ((unsigned long long)a * 65536 + (unsigned long long)b)) * 0x100000001b3ull;
            return r[a] == -1 || r[a] < r[b];
        });
        std::cout << theHead << "\n";
        for (size_t k = 0; k < theOrder.size(); k++) std::cout << (k ? " " : "") << theOrder[k];
        std::cout << "\n" << theCount << " " << theHash << "\n";
    }
    return 0;
}
