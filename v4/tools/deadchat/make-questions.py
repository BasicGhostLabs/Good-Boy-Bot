#!/usr/bin/env python3
"""Builds ../../crates/gb-core/assets/deadchat.tsv: the dead chat conversation starters (topic<TAB>question).

Questions come from two places:
  * hand-written ones in hand.txt, one per line:  topic|question
  * the lists in lists.py, each put into a few question shapes that fit every item in that list.
Everything is checked (ends with ? or ., no doubled spaces, no repeats, fits one Discord line) and the build stops
if anything is wrong or there are fewer than 10,000. Run:  python3 make-questions.py
"""
import os, random, re, sys
from lists import *

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, '..', '..', 'crates', 'gb-core', 'assets', 'deadchat.tsv')
rng = random.Random(20261224)
rows = []

def cap(s):
    return s[0].upper() + s[1:] if s else s

def add(topic, text):
    rows.append((topic, cap(text.strip())))

def a(word):
    w = word.lower()
    vowel = w[0] in 'aeiou' and not w.startswith(('uni', 'eu', 'one'))
    return ('an ' if vowel else 'a ') + word

def each(topic, items, shapes, **extra):
    for item in items:
        for shape in shapes:
            add(topic, shape.format(x=item, X=cap(item), ax=a(item), **extra))

# --- gaming -----------------------------------------------------------------------------------------------------
each('gaming', GAMES, [
    'Have you ever played {x}? Would you recommend it?',
    'Rate {x} out of 10. No explaining allowed.',
    'What is your hottest take about {x}?',
    'If {x} got a sequel tomorrow, what is the one thing it needs?',
    'Who here has the most hours in {x}?',
    'Best memory you have from playing {x}? Go.',
    'What would you change about {x} if you were in charge?',
    'Would {x} make a good movie, or should it stay a game?',
    'Is {x} better solo or with friends?',
    'What is the most underrated thing about {x}?',
    'Describe {x} badly, and let everyone guess it.',
    'Does {x} hold up today, or is it nostalgia talking?',
    'Which soundtrack moment in {x} lives in your head rent-free?',
    'Who would you want on your team in {x}, from this server?',
])
each('gaming', GENRES, [
    'What is the best {x} game you have ever played?',
    'Are {x} games your thing, or do you avoid them?',
    'Recommend one {x} game to someone who has never tried one.',
    'What makes {ax} game great instead of just okay?',
    'Most overrated {x} game? Be brave.',
    'If you made {ax} game, what would the twist be?',
    'What {x} game do you keep coming back to?',
    'What was the first {x} game you ever played?',
])
each('gaming', CONSOLES, [
    'What is the best game on {x}?',
    'Did you grow up with {x}? What did you play on it?',
    'Is {x} the best console of its time?',
    'One game you would save if every copy on {x} disappeared?',
    'What is your favorite memory of {x}?',
    'Would you buy {x} again today?',
])
# --- furry ------------------------------------------------------------------------------------------------------
species = [s.split('/') for s in SPECIES]
for one, many in species:
    for shape in [
        'If your fursona were {a}, what would their name be?',
        'What color scheme would {a} fursona have?',
        '{Many}: an underrated species or an overrated one?',
        'Best {one} character in any game, show or movie?',
        'Would {a} fursona be a hero, a villain or a chaotic neutral?',
        'What job would {a} have in a city full of furries?',
        'Draw your fursona as {a}. What would you change about them?',
        'What would {a} fursuit need to look amazing?',
        'Name one fun fact about {many} that most people don\'t know.',
        'If {many} ran a server, what would the rules be?',
    ]:
        add('furry', shape.format(a=a(one), one=one, many=many, Many=cap(many)))
# --- food -------------------------------------------------------------------------------------------------------
each('food', FOODS, [
    'Rate {x} out of 10.',
    '{X}: better homemade or from a restaurant?',
    '{X}: overrated or underrated?',
    'What is the best place you have ever had {x}?',
    'Could you eat {x} every day for a month?',
    'What is the perfect drink to go with {x}?',
    'Who here can actually make good {x}?',
    'What is the weirdest thing you have ever put on {x}?',
    'Sweet, spicy or plain: how do you like your {x}?',
    'Describe the perfect {x} in five words.',
    'Is {x} a breakfast food if you eat it at 8 AM?',
    'What is your go-to order when you get {x}?',
])
pairs = set()
while len(pairs) < 500:
    x, y = rng.sample(FOODS, 2)
    if (y, x) not in pairs:
        pairs.add((x, y))
for x, y in sorted(pairs):
    add('food', f'{cap(x)} or {y}: you can only have one for a whole year.')
each('food', CUISINES, [
    'What is your favorite {x} dish?',
    'Best {x} restaurant you have ever been to?',
    'What {x} dish should everyone try at least once?',
    'Have you ever cooked {x} food at home? How did it go?',
    'What is one {x} dish you have always wanted to try?',
    'Is {x} food comfort food for you?',
])
# --- cars -------------------------------------------------------------------------------------------------------
each('cars', CARS, [
    'Dream spec for {ax}: color, wheels, everything. Go.',
    'Would the {x} be a good daily driver?',
    'Is the {x} worth what people pay for it?',
    'Have you ever driven or ridden in {ax}?',
    'Manual or automatic in {ax}?',
    'What is the {x} famous for, in your opinion?',
    'If someone gave you {ax} today, what is the first road trip?',
    'Stock or modified: how would you keep {ax}?',
    'Best video game to drive {ax} in?',
    'Rate the {x} out of 10 on looks alone.',
])
cars = set()
while len(cars) < 400:
    x, y = rng.sample(CARS, 2)
    if (y, x) not in cars:
        cars.add((x, y))
for x, y in sorted(cars):
    add('cars', f'Would you rather daily {a(x)} or {a(y)}?')
# --- movies and shows -------------------------------------------------------------------------------------------
each('movies', MOVIES, [
    'What is your favorite scene in {x}?',
    'Rate {x} out of 10. No spoilers.',
    'Is {x} overrated, underrated or rated just right?',
    'Who is the best character in {x}?',
    'Would you watch a remake of {x}, or leave it alone?',
    'What is one thing you would change about {x}?',
    'How many times have you watched {x}?',
    'Who here has never seen {x}? Explain yourself.',
    'If you could live in the world of {x} for a week, would you?',
])
each('anime', ANIME, [
    'Who is your favorite character in {x}?',
    'Would you recommend {x} to someone new to anime?',
    'Best fight or moment in {x}?',
    'Rate {x} out of 10.',
    'Sub or dub for {x}?',
    'Which opening from {x} is the best?',
    'If you were in {x}, what would your power or role be?',
    'Is {x} worth finishing if you stopped halfway?',
])
# --- music ------------------------------------------------------------------------------------------------------
each('music', GENRES_MUSIC, [
    'What is the best {x} song of all time?',
    'Recommend one {x} artist everyone should hear.',
    'Do you listen to {x}? What got you into it?',
    'What {x} song would you play to convert a hater?',
    'Best {x} album to listen to start to finish?',
    'Is {x} good for studying or working, or too distracting?',
    'What is your guilty pleasure {x} song?',
])
# --- animals ----------------------------------------------------------------------------------------------------
each('animals', ANIMALS, [
    'Would you ever keep {x} as pets?',
    'What is the funniest thing you have ever seen {x} do?',
    'Show of hands: who here has {x}? Tell us about them.',
    'What do people get wrong about {x}?',
    'If {x} could talk, what would they complain about first?',
    'What would you name a pair of {x}?',
    '{X}: cute, cool or terrifying?',
    'What would {x} be like as roommates?',
])
# --- travel -----------------------------------------------------------------------------------------------------
each('travel', PLACES, [
    'Have you ever been to {x}? What was it like?',
    'Would you rather visit {x} in summer or in winter?',
    'What is the first thing you would do in {x}?',
    'What food would you try first in {x}?',
    'Could you see yourself living in {x}?',
    'What is {x} most underrated for?',
    'If someone paid for a week in {x}, would you go tomorrow?',
    'What would be on your packing list for {x}?',
])
# --- sports, hobbies, books -------------------------------------------------------------------------------------
each('sports', SPORTS, [
    'Do you play or watch {x}?',
    'What is the best {x} moment you have ever seen?',
    'Who is the greatest of all time in {x}?',
    'Would you be any good at {x} if you tried it today?',
    'What is the hardest part of {x}?',
    'What would make {x} more fun to watch?',
    'Best video game version of {x}?',
])
each('hobbies', HOBBIES, [
    'Who here is into {x}? Share something you are proud of.',
    'How did you get into {x}?',
    'What is the best tip for someone starting {x}?',
    'Have you ever wanted to try {x}? What is stopping you?',
    'What is the most money you have spent on {x}?',
    'Is {x} relaxing or stressful for you?',
    'What is your biggest {x} fail?',
])
each('books', BOOKS, [
    'Have you read {x}? Was it worth it?',
    'Who is your favorite character in {x}?',
    'Was {x} better as a book or on screen?',
    'Would you recommend {x} to a friend who never reads?',
    'What would you change about the ending of {x}?',
    'Which character from {x} would you be?',
])
# --- hand-written -----------------------------------------------------------------------------------------------
for line in open(os.path.join(HERE, 'hand.txt'), encoding='utf8'):
    line = line.strip()
    if not line or line.startswith('#'):
        continue
    topic, text = line.split('|', 1)
    add(topic, text)

# --- checks -----------------------------------------------------------------------------------------------------
seen, out, bad = set(), [], []
for topic, text in rows:
    k = re.sub(r'\W+', ' ', text.lower()).strip()
    if k in seen:
        continue
    seen.add(k)
    if not re.fullmatch(r'[a-z]+', topic):
        bad.append(f'topic {topic!r}')
    if not text.endswith(('?', '.', '!')) or '  ' in text or '\t' in text or len(text) > 200:
        bad.append(text)
    if re.search(r'\{|\}', text):
        bad.append(text)
    out.append((topic, text))
if bad:
    sys.exit('Bad questions:\n' + '\n'.join(bad[:30]))
if len(out) < 10000:
    sys.exit(f'Only {len(out)} questions, 10,000 are needed.')
with open(OUT, 'w', encoding='utf8') as f:
    f.write('# Dead chat conversation starters. Made by v4/tools/deadchat/make-questions.py. topic<TAB>question\n')
    for topic, text in out:
        f.write(f'{topic}\t{text}\n')
from collections import Counter
print(len(out), 'questions:', dict(Counter(t for t, _ in out)))
