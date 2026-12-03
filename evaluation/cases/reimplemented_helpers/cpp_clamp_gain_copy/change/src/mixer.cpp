float clamp_gain(float gain, float lowest, float highest) {
    if (gain < lowest) {
        return lowest;
    }
    if (gain > highest) {
        return highest;
    }
    return gain;
}
