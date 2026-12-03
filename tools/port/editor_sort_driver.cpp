// tools/port/editor_sort_proof.py's C++ half: std::sort (the MSVC STL's, built by clang-cl as the game is) over the
// scenario editor's real lists. Input: the Rust half's file (per case four lines: the head, the ids, the names' ranks
// under the real comparators, Rust's order); output: per case the head and std::sort's order, as indices.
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
    std::string theHead, theIds, theRanks, theRust;
    while (std::getline(theFile, theHead) && std::getline(theFile, theIds) && std::getline(theFile, theRanks) &&
           std::getline(theFile, theRust)) {
        const std::vector<long long> r = Numbers(theRanks);
        std::vector<long> theOrder(r.size());
        for (size_t k = 0; k < r.size(); k++) theOrder[k] = (long)k;
        std::sort(theOrder.begin(), theOrder.end(),
                  [&r](const long& a, const long& b) { return r[a] == -1 || r[a] < r[b]; });
        std::cout << theHead << "\n";
        for (size_t k = 0; k < theOrder.size(); k++) std::cout << (k ? " " : "") << theOrder[k];
        std::cout << "\n";
    }
    return 0;
}
