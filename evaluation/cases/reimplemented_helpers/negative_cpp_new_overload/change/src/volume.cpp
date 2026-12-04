float clamp_volume(float volume, float minimum, float maximum) {
    if (volume < minimum) {
        return minimum;
    }
    if (volume > maximum) {
        return maximum;
    }
    return volume;
}

int clamp_volume(int volume, int minimum, int maximum) {
    if (volume < minimum) {
        return minimum;
    }
    if (volume > maximum) {
        return maximum;
    }
    return volume;
}
