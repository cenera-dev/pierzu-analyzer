// renamed_clones negative (C++, near-miss): renamed bodies where one uses `nullptr` (kept verbatim)
// and the other uses `0` (NUM), on lines 9 and 22.
// Expected: no findings.

struct Node { int key; Node* next; };

Node* find_key(Node* head, int key, int limit) {
    int steps = 0;
    Node* found = nullptr;
    for (Node* n = head; n != 0 && steps < limit; n = n->next) {
        if (n->key == key) {
            found = n;
            break;
        }
        steps += 1;
    }
    return steps >= limit ? head : found;
}

Node* find_id(Node* first, int id, int cap) {
    int hops = 0;
    Node* hit = 0;
    for (Node* m = first; m != 0 && hops < cap; m = m->next) {
        if (m->key == id) {
            hit = m;
            break;
        }
        hops += 1;
    }
    return hops >= cap ? first : hit;
}
