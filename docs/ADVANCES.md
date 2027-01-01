# The advances

Made from the rules by `book::advances_page`, and a test compares it. An arrow goes from what is
needed to what it leads to. The next age asks for everything but the dashed ones.

## Ancient Times

```mermaid
flowchart LR
    t1["<b>Alphabet</b><br>Curragh"]
    t8["<b>Bronze Working</b><br>Colossus, Spearman"]
    t9["<b>Ceremonial Burial</b><br>Temple"]
    t12["<b>Code of Laws</b><br>Courthouse"]
    t18["<b>Construction</b><br>Aqueduct, Great Wall, Colosseum"]
    t19["<b>Currency</b><br>Marketplace"]
    t34["<b>Horseback Riding</b><br>Horseman"]
    t37["<b>Iron Working</b><br>Swordsman"]
    t44["<b>Map Making</b><br>Harbor, Lighthouse, Galley"]
    t45["<b>Masonry</b><br>City Walls, Palace, Pyramids"]
    t47["<b>Mathematics</b><br>Statue of Zeus, Catapult"]
    t52["<b>Monarchy</b><br>Hanging Gardens"]
    t54["<b>Mysticism</b><br>Oracle"]
    t58["<b>Philosophy</b><br>Mausoleum of Mausolos"]
    t61["<b>Polytheism</b><br>Temple of Artemis"]
    t62["<b>Pottery</b><br>Granary"]
    t79["<b>The Republic</b>"]
    t80["<b>The Wheel</b><br>Chariot"]
    t85["<b>Warrior Code</b><br>Archer"]
    t86["<b>Writing</b>"]
    t90["<b>Literature</b><br>Library, Great Library"]
    t86 --> t12
    t37 --> t18
    t47 --> t18
    t47 --> t19
    t80 --> t34
    t85 --> t34
    t8 --> t37
    t86 --> t44
    t62 --> t44
    t45 --> t47
    t1 --> t47
    t85 --> t52
    t61 --> t52
    t9 --> t54
    t86 --> t58
    t54 --> t61
    t58 --> t79
    t12 --> t79
    t1 --> t86
    t86 --> t90
    classDef extra stroke-dasharray: 5 4
    class t52,t79,t90 extra
```

## Middle Ages

```mermaid
flowchart LR
    t3["<b>Astronomy</b><br>Copernicus' Observatory, Explorer, Caravel"]
    t6["<b>Banking</b><br>Bank"]
    t10["<b>Chemistry</b>"]
    t11["<b>Chivalry</b><br>Knights Templar, Knight"]
    t20["<b>Democracy</b>"]
    t21["<b>Economics</b><br>A.Smith's Trading Co."]
    t24["<b>Engineering</b><br>Trebuchet"]
    t28["<b>Feudalism</b><br>Sun Tzu's War Academy, Pikeman, Medieval Infantry"]
    t33["<b>Gunpowder</b><br>Musketman"]
    t36["<b>Invention</b><br>Leonardo's Workshop, Longbowman"]
    t43["<b>Magnetism</b><br>Frigate, Galleon, Privateer"]
    t49["<b>Metallurgy</b><br>Coastal Defense, Cannon"]
    t53["<b>Monotheism</b><br>Cathedral"]
    t55["<b>Navigation</b><br>Magellan's Expedition"]
    t59["<b>Physics</b>"]
    t81["<b>Theology</b><br>Sistine Chapel"]
    t82["<b>Theory of Gravity</b><br>Isaac Newton's College"]
    t84["<b>Education</b><br>University"]
    t87["<b>Free Artistry</b><br>Shakespeare's Theater"]
    t91["<b>Military Tradition</b><br>Military Academy, Cavalry"]
    t92["<b>Music Theory</b><br>J.S. Bach's Cathedral"]
    t93["<b>Printing Press</b>"]
    t84 --> t3
    t84 --> t6
    t33 --> t10
    t53 --> t11
    t28 --> t11
    t93 --> t20
    t6 --> t20
    t6 --> t21
    t36 --> t33
    t28 --> t36
    t24 --> t36
    t59 --> t43
    t10 --> t49
    t3 --> t55
    t3 --> t59
    t10 --> t59
    t53 --> t81
    t59 --> t82
    t81 --> t84
    t20 --> t87
    t49 --> t91
    t84 --> t92
    t81 --> t93
    classDef extra stroke-dasharray: 5 4
    class t11,t20,t21,t55,t87,t91,t92,t93 extra
```

## Industrial Age

```mermaid
flowchart LR
    t0["<b>Advanced Flight</b><br>Helicopter, Paratrooper"]
    t2["<b>Amphibious Warfare</b><br>Marine"]
    t4["<b>Atomic Theory</b>"]
    t14["<b>Combustion</b><br>Transport, Destroyer, Cruiser"]
    t15["<b>Communism</b><br>Police Station"]
    t17["<b>Nationalism</b><br>Rifleman"]
    t22["<b>Electricity</b>"]
    t23["<b>Electronics</b><br>Hydro Plant, Hoover Dam, Civil Defense"]
    t26["<b>Espionage</b><br>Intelligence Agency, Secret Police HQ"]
    t29["<b>Flight</b><br>Airport, Fighter, Bomber, Flak"]
    t35["<b>Industrialization</b><br>Factory, Power Plant, Universal Suffrage"]
    t46["<b>Mass Production</b><br>Commercial Dock, Carrier, Submarine, Battleship"]
    t48["<b>Medicine</b>"]
    t51["<b>Motorized Transportation</b><br>Tank"]
    t66["<b>Refining</b>"]
    t70["<b>Sanitation</b><br>Hospital"]
    t75["<b>Steel</b>"]
    t78["<b>The Corporation</b><br>Stock Exchange"]
    t94["<b>Replaceable Parts</b><br>Infantry, Artillery, Guerilla"]
    t96["<b>Scientific Method</b><br>Theory of Evolution"]
    t97["<b>Steam Power</b><br>Ironclad"]
    t99["<b>Fascism</b>"]
    t100["<b>Ironclads</b>"]
    t29 --> t0
    t23 --> t0
    t51 --> t0
    t46 --> t2
    t96 --> t4
    t66 --> t14
    t75 --> t14
    t17 --> t15
    t97 --> t22
    t4 --> t23
    t17 --> t26
    t35 --> t26
    t14 --> t29
    t97 --> t35
    t14 --> t46
    t94 --> t46
    t46 --> t51
    t78 --> t66
    t48 --> t70
    t78 --> t75
    t35 --> t78
    t22 --> t94
    t48 --> t96
    t22 --> t96
    t17 --> t99
    t97 --> t100
    classDef extra stroke-dasharray: 5 4
    class t0,t2,t15,t17,t26,t70,t99,t100 extra
```

## Modern Times

```mermaid
flowchart LR
    t16["<b>Computers</b><br>Research Lab, SETI Program, Mech Infantry"]
    t25["<b>Ecology</b><br>Mass Transit, Solar Plant"]
    t39["<b>The Laser</b><br>SS Planetary Party Lounge"]
    t50["<b>Miniaturization</b><br>Offshore Platform, Internet"]
    t56["<b>Fission</b><br>Manhattan Project, United Nations, Nuclear Submarine"]
    t57["<b>Nuclear Power</b><br>Nuclear Plant"]
    t60["<b>Synthetic Fibers</b><br>SS Storage/Supply, SS Exterior Casing, Modern Paratrooper, Modern Armor"]
    t65["<b>Recycling</b><br>Recycling Center"]
    t68["<b>Robotics</b><br>Mfg. Plant, SS Stasis Chamber, Radar Artillery, AEGIS Cruiser"]
    t69["<b>Rocketry</b><br>SAM Battery, Cruise Missile, Jet Fighter, TOW Infantry, Mobile SAM"]
    t72["<b>Space Flight</b><br>Apollo Program, SS Engine, SS Docking Bay, SS Cockpit, Tactical Nuke"]
    t73["<b>Stealth</b><br>Stealth Fighter, Stealth Bomber"]
    t76["<b>Superconductor</b><br>SS Fuel Cells, SS Life Support System"]
    t88["<b>Genetics</b><br>Cure For Cancer, Longevity"]
    t89["<b>Integrated Defense</b><br>SDI Defense"]
    t95["<b>Satellites</b><br>SS Thrusters, ICBM"]
    t98["<b>Smart Weapons</b>"]
    t57 --> t39
    t16 --> t39
    t16 --> t50
    t56 --> t57
    t25 --> t60
    t25 --> t65
    t39 --> t68
    t50 --> t68
    t69 --> t72
    t60 --> t73
    t56 --> t76
    t72 --> t76
    t50 --> t88
    t76 --> t89
    t95 --> t89
    t98 --> t89
    t72 --> t95
    t95 --> t98
    t39 --> t98
```
