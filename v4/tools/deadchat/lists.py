# Topic lists for make-questions.py. Plain data: names of games, foods, cars and so on.

GAMES = """Minecraft|Fortnite|Roblox|Terraria|Stardew Valley|Valorant|League of Legends|Overwatch 2|Apex Legends|Rocket League
The Legend of Zelda: Breath of the Wild|Tears of the Kingdom|Super Mario Odyssey|Mario Kart 8|Super Smash Bros. Ultimate|Animal Crossing: New Horizons|Splatoon 3|Pokémon Scarlet and Violet|Pokémon Legends: Arceus|Metroid Dread
Elden Ring|Dark Souls|Bloodborne|Sekiro|Hollow Knight|Celeste|Hades|Hades II|Dead Cells|Cuphead
The Witcher 3|Cyberpunk 2077|Skyrim|Fallout 4|Fallout: New Vegas|Baldur's Gate 3|Mass Effect|Dragon Age|Starfield|Red Dead Redemption 2
Grand Theft Auto V|The Last of Us|God of War|Ghost of Tsushima|Horizon Zero Dawn|Spider-Man 2|Uncharted 4|Death Stranding|Detroit: Become Human|Days Gone
Call of Duty: Warzone|Counter-Strike 2|Rainbow Six Siege|Destiny 2|Halo Infinite|Battlefield 2042|Titanfall 2|Doom Eternal|Team Fortress 2|Left 4 Dead 2
Portal 2|Half-Life 2|BioShock|Subnautica|No Man's Sky|Outer Wilds|Factorio|Satisfactory|RimWorld|Kerbal Space Program
The Sims 4|Cities: Skylines|Civilization VI|Age of Empires II|StarCraft II|Stellaris|Crusader Kings III|Planet Zoo|Two Point Hospital|Euro Truck Simulator 2
Among Us|Fall Guys|Phasmophobia|Lethal Company|Valheim|Rust|ARK: Survival Evolved|Don't Starve Together|Sea of Thieves|Deep Rock Galactic
It Takes Two|Overcooked 2|Portal|Undertale|Deltarune|OMORI|Night in the Woods|Firewatch|Life is Strange|What Remains of Edith Finch
Final Fantasy VII Remake|Final Fantasy XIV|Final Fantasy X|Persona 5|Kingdom Hearts|Dragon Quest XI|Xenoblade Chronicles|Fire Emblem: Three Houses|Monster Hunter: World|Genshin Impact
Honkai: Star Rail|Zenless Zone Zero|Wuthering Waves|Arknights|Blue Archive|Palworld|Helldivers 2|Baldur's Gate 2|Diablo IV|Path of Exile
World of Warcraft|RuneScape|Old School RuneScape|Guild Wars 2|Elder Scrolls Online|Black Desert|Lost Ark|Warframe|EVE Online|MapleStory
Dota 2|Smite|Brawl Stars|Clash Royale|Clash of Clans|Pokémon GO|Candy Crush|Geometry Dash|Beat Saber|osu!
Street Fighter 6|Tekken 8|Mortal Kombat 1|Guilty Gear Strive|Super Mario Bros. Wonder|Kirby and the Forgotten Land|Donkey Kong Country|Luigi's Mansion 3|Pikmin 4|Super Mario Galaxy
Sonic Frontiers|Sonic Mania|Crash Bandicoot|Spyro|Ratchet & Clank|Sly Cooper|Jak and Daxter|Banjo-Kazooie|Rayman Legends|A Hat in Time
Resident Evil 4|Resident Evil Village|Silent Hill 2|Dead Space|Alien: Isolation|Five Nights at Freddy's|Outlast|Amnesia|Little Nightmares|Inside
Assassin's Creed Valhalla|Assassin's Creed Black Flag|Far Cry 5|Watch Dogs 2|Tom Clancy's The Division 2|Hitman 3|Dishonored|Prey|Deus Ex|Metal Gear Solid V
Forza Horizon 5|Gran Turismo 7|Need for Speed Heat|Burnout Paradise|Trackmania|F1 24|BeamNG.drive|Wreckfest|Mario Kart Wii|Crash Team Racing
FIFA|NBA 2K|Madden NFL|Tony Hawk's Pro Skater|Skate|Wii Sports|Rock Band|Guitar Hero|Just Dance|Ring Fit Adventure
Slay the Spire|Balatro|Vampire Survivors|The Binding of Isaac|Risk of Rain 2|Enter the Gungeon|Spelunky 2|Noita|Inscryption|Loop Hero
Disco Elysium|Pentiment|Return of the Obra Dinn|Papers, Please|Her Story|Stray|Tunic|Ori and the Will of the Wisps|Gris|Journey
Shovel Knight|Katamari Damacy|Okami|Ico|Shadow of the Colossus|The Last Guardian|NieR: Automata|Bayonetta|Devil May Cry 5|Metal Gear Rising
Pokémon Red and Blue|Pokémon Emerald|Pokémon HeartGold|Ocarina of Time|Majora's Mask|The Wind Waker|Twilight Princess|Super Mario 64|GoldenEye 007|Tetris
Pac-Man|Space Invaders|Street Fighter II|Super Metroid|Chrono Trigger|EarthBound|Castlevania: Symphony of the Night|Final Fantasy VI|Diablo II|Half-Life""".replace('\n', '|').split('|')

GENRES = """battle royale|soulslike|metroidvania|roguelike|cozy farming|survival crafting|open-world RPG|JRPG|MMO|racing
fighting|rhythm|horror|puzzle|strategy|city-building|platformer|first-person shooter|visual novel|party
sandbox|stealth|tower defense|card battler|sports|simulation|idle|point-and-click adventure|dating sim|walking simulator""".replace('\n', '|').split('|')

CONSOLES = """the Nintendo Switch|the PlayStation 5|the PlayStation 2|the Xbox 360|the Nintendo 64|the Game Boy Advance|the Nintendo DS|the Wii|the Steam Deck|the GameCube
the Sega Genesis|the Super Nintendo|the original PlayStation|the Xbox Series X|the PSP|the 3DS|the Dreamcast|the Wii U|the Game Boy Color|the Atari 2600""".replace('\n', '|').split('|')

# (name, plural, article)
SPECIES = """wolf/wolves|fox/foxes|husky/huskies|dragon/dragons|cat/cats|tiger/tigers|lion/lions|snow leopard/snow leopards|red panda/red pandas|raccoon/raccoons
otter/otters|deer/deer|rabbit/rabbits|bat/bats|bear/bears|hyena/hyenas|shark/sharks|protogen/protogens|sergal/sergals|dutch angel dragon/dutch angel dragons
synth/synths|avali/avali|kobold/kobolds|gryphon/gryphons|horse/horses|skunk/skunks|possum/possums|cheetah/cheetahs|jackal/jackals|coyote/coyotes
lynx/lynxes|panther/panthers|kangaroo/kangaroos|crow/crows|owl/owls|hawk/hawks|eagle/eagles|parrot/parrots|frog/frogs|lizard/lizards
snake/snakes|ferret/ferrets|mouse/mice|rat/rats|hamster/hamsters|squirrel/squirrels|badger/badgers|wolverine/wolverines|moth/moths|bee/bees
goat/goats|sheep/sheep|cow/cows|pig/pigs|hedgehog/hedgehogs|axolotl/axolotls|dinosaur/dinosaurs|sea serpent/sea serpents|unicorn/unicorns|phoenix/phoenixes
manokit/manokits|wickerbeast/wickerbeasts|maned wolf/maned wolves|fennec fox/fennec foxes|arctic fox/arctic foxes|border collie/border collies|german shepherd/german shepherds|corgi/corgis|shiba inu/shiba inus|doberman/dobermans
jaguar/jaguars|ocelot/ocelots|serval/servals|caracal/caracals|leopard/leopards|polar bear/polar bears|panda/pandas|koala/koalas|seal/seals|orca/orcas""".replace('\n', '|').split('|')

FOODS = """pizza|tacos|burritos|sushi|ramen|pho|pad thai|fried rice|dumplings|bao buns
burgers|hot dogs|fried chicken|chicken nuggets|chicken wings|mac and cheese|grilled cheese|BLT sandwiches|club sandwiches|meatball subs
spaghetti|lasagna|carbonara|risotto|gnocchi|ravioli|garlic bread|bruschetta|caprese salad|minestrone
curry|butter chicken|tikka masala|biryani|samosas|naan|dal|falafel|shawarma|hummus
gyros|kebabs|paella|empanadas|arepas|pupusas|tamales|enchiladas|quesadillas|nachos
pancakes|waffles|French toast|crepes|bagels|croissants|breakfast burritos|eggs Benedict|omelets|avocado toast
bacon|hash browns|biscuits and gravy|cinnamon rolls|donuts|muffins|scones|granola|oatmeal|cereal
steak|ribs|brisket|pulled pork|barbecue chicken|meatloaf|pot roast|shepherd's pie|fish and chips|lobster rolls
clam chowder|gumbo|jambalaya|chili|tomato soup|chicken noodle soup|French onion soup|miso soup|tom yum|kimchi stew
bibimbap|Korean barbecue|bulgogi|tteokbokki|kimchi|onigiri|katsu curry|tempura|udon|okonomiyaki
poutine|pierogi|schnitzel|bratwurst|pretzels|goulash|borscht|moussaka|spanakopita|baklava
ice cream|cheesecake|brownies|chocolate chip cookies|apple pie|pumpkin pie|tiramisu|churros|mochi|crème brûlée
popcorn|potato chips|French fries|onion rings|mozzarella sticks|pickles|trail mix|beef jerky|cheese curds|pretzel bites
salads|smoothies|poke bowls|acai bowls|wraps|stir fry|veggie burgers|tofu|lentil soup|stuffed peppers
lemonade|iced tea|bubble tea|hot chocolate|milkshakes|coffee|matcha lattes|energy drinks|orange juice|root beer""".replace('\n', '|').split('|')

CUISINES = """Italian|Mexican|Japanese|Chinese|Korean|Thai|Vietnamese|Indian|Greek|Lebanese
Ethiopian|Turkish|French|Spanish|Brazilian|Peruvian|Cajun|Southern|Caribbean|Filipino""".replace('\n', '|').split('|')

CARS = """Toyota Supra|Nissan GT-R|Mazda MX-5 Miata|Honda Civic Type R|Subaru WRX STI|Mitsubishi Lancer Evolution|Nissan Skyline R34|Toyota AE86|Mazda RX-7|Honda NSX
Ford Mustang|Chevrolet Camaro|Dodge Challenger|Dodge Charger|Chevrolet Corvette|Ford GT|Pontiac Firebird|Plymouth Barracuda|Shelby Cobra|Buick Grand National
Porsche 911|BMW M3|Mercedes-AMG G63|Audi R8|Volkswagen Golf GTI|Audi RS6|BMW E30|Mercedes 190E|Porsche Taycan|Volkswagen Beetle
Ferrari F40|Lamborghini Countach|McLaren F1|Bugatti Chiron|Koenigsegg Jesko|Pagani Zonda|Ferrari 458|Lamborghini Huracán|Aston Martin DB5|Lotus Elise
Tesla Model 3|Tesla Cybertruck|Rivian R1T|Ford F-150|Ram 1500|Toyota Tacoma|Jeep Wrangler|Ford Bronco|Toyota Land Cruiser|Land Rover Defender
Honda Accord|Toyota Corolla|Toyota Camry|Honda CR-V|Subaru Outback|Mazda3|Hyundai Elantra N|Kia Stinger|Volvo 240|Saab 900
Mini Cooper|Fiat 500|Toyota Prius|Honda Fit|Chevrolet Impala|Cadillac Escalade|Lincoln Continental|DeLorean DMC-12|Volkswagen Bus|Ford Model T
Nissan 350Z|Toyota GR86|Hyundai Ioniq 5|Lexus LFA|Acura Integra|Toyota MR2|Nissan Silvia S15|Mazda RX-8|Honda S2000|BMW i8""".replace('\n', '|').split('|')

MOVIES = """Star Wars|The Lord of the Rings|Harry Potter|The Matrix|Jurassic Park|Back to the Future|Indiana Jones|The Avengers|Spider-Man: Into the Spider-Verse|The Dark Knight
Inception|Interstellar|Dune|Blade Runner 2049|Mad Max: Fury Road|John Wick|Top Gun: Maverick|Pirates of the Caribbean|Shrek|Toy Story
Finding Nemo|The Lion King|Zootopia|Moana|Frozen|Coco|Up|Ratatouille|WALL-E|Inside Out
Spirited Away|My Neighbor Totoro|Howl's Moving Castle|Princess Mononoke|Kiki's Delivery Service|Your Name|Akira|Ghost in the Shell|The Iron Giant|How to Train Your Dragon
Kung Fu Panda|Puss in Boots: The Last Wish|The Bad Guys|Fantastic Mr. Fox|Isle of Dogs|Robin Hood (1973)|Bolt|Sing|The Secret Life of Pets|Ice Age
Everything Everywhere All at Once|Parasite|Get Out|Knives Out|The Grand Budapest Hotel|Ferris Bueller's Day Off|The Princess Bride|Ghostbusters|Gremlins|E.T.
The Shawshank Redemption|Forrest Gump|Titanic|Avatar|Gladiator|The Lion King (2019)|Pacific Rim|Godzilla Minus One|King Kong|Jaws
Stranger Things|Breaking Bad|The Office|Parks and Recreation|Brooklyn Nine-Nine|Friends|The Simpsons|Futurama|SpongeBob SquarePants|Avatar: The Last Airbender
Arcane|The Mandalorian|Game of Thrones|The Witcher (show)|The Last of Us (show)|Bluey|Gravity Falls|Adventure Time|Steven Universe|Rick and Morty
Doctor Who|Sherlock|The Boys|Wednesday|Squid Game|The Bear|Severance|Ted Lasso|Only Murders in the Building|BoJack Horseman""".replace('\n', '|').split('|')

ANIME = """Naruto|One Piece|Dragon Ball Z|Attack on Titan|Demon Slayer|Jujutsu Kaisen|My Hero Academia|Fullmetal Alchemist: Brotherhood|Death Note|Hunter x Hunter
Spy x Family|Chainsaw Man|Frieren|Bleach|Sailor Moon|Cowboy Bebop|Neon Genesis Evangelion|Mob Psycho 100|One Punch Man|Haikyuu!!
Beastars|Odd Taxi|Pokémon (anime)|Digimon|Yu-Gi-Oh!|Sword Art Online|Re:Zero|Steins;Gate|Tokyo Ghoul|Vinland Saga
Fruits Basket|Ouran High School Host Club|Toradora!|Kaguya-sama: Love Is War|Violet Evergarden|A Silent Voice|Made in Abyss|The Promised Neverland|Dr. Stone|Fire Force
JoJo's Bizarre Adventure|Gurren Lagann|Kill la Kill|Cyberpunk: Edgerunners|Blue Lock|Solo Leveling|Dandadan|Oshi no Ko|Bocchi the Rock!|K-On!""".replace('\n', '|').split('|')

GENRES_MUSIC = """pop|rock|metal|punk|hip-hop|rap|R&B|jazz|blues|country
EDM|house|techno|drum and bass|dubstep|lo-fi|synthwave|K-pop|J-pop|reggaeton
classical|indie|folk|emo|ska|funk|disco|soul|video game music|movie soundtracks""".replace('\n', '|').split('|')

ANIMALS = """dogs|cats|horses|rabbits|hamsters|guinea pigs|ferrets|parrots|chickens|goats
snakes|lizards|turtles|frogs|axolotls|fish|hermit crabs|tarantulas|rats|hedgehogs
otters|red pandas|capybaras|penguins|sloths|octopuses|dolphins|elephants|giraffes|owls""".replace('\n', '|').split('|')

PLACES = """Japan|Iceland|New Zealand|Italy|Greece|Mexico|Canada|Norway|Scotland|Ireland
Brazil|Peru|Egypt|Morocco|South Korea|Thailand|Vietnam|Australia|Switzerland|the Netherlands
Spain|Portugal|France|Germany|Poland|Croatia|Turkey|India|Kenya|Costa Rica
New York City|Tokyo|Paris|London|Seoul|Rome|Barcelona|Los Angeles|Las Vegas|Chicago
New Orleans|Hawaii|Alaska|the Grand Canyon|Yellowstone|the Swiss Alps|the Amazon rainforest|Antarctica|the Sahara|the Great Barrier Reef""".replace('\n', '|').split('|')

SPORTS = """soccer|basketball|American football|baseball|hockey|tennis|volleyball|golf|skateboarding|snowboarding
skiing|surfing|swimming|boxing|MMA|wrestling|Formula 1|NASCAR|rugby|cricket
table tennis|badminton|bowling|rock climbing|cycling|running|archery|fencing|esports|curling""".replace('\n', '|').split('|')

HOBBIES = """drawing|painting|photography|knitting|crocheting|sewing|cooking|baking|gardening|woodworking
3D printing|building PCs|coding|writing|journaling|reading|playing guitar|playing piano|singing|DJing
fishing|hiking|camping|skating|dancing|yoga|lifting|collecting cards|LEGO|model kits
cosplay|fursuit making|puzzles|board games|tabletop RPGs|chess|speedrunning|streaming|video editing|making music""".replace('\n', '|').split('|')

BOOKS = """Harry Potter|The Hobbit|The Hunger Games|Percy Jackson|Warriors (the cat books)|Redwall|Watership Down|The Chronicles of Narnia|A Song of Ice and Fire|Dune (the book)
The Martian|Ready Player One|Project Hail Mary|The Name of the Wind|Mistborn|The Way of Kings|Discworld|Good Omens|The Hitchhiker's Guide to the Galaxy|Ender's Game
1984|Fahrenheit 451|To Kill a Mockingbird|The Great Gatsby|Frankenstein|Dracula|The Outsiders|Holes|Wings of Fire|Diary of a Wimpy Kid""".replace('\n', '|').split('|')

SNACK_PAIRS = None
